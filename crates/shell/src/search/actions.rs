//! Search action availability and copy reconciled with the spec.
//!
//! The engine emits static capability rows; this module normalizes their
//! display order and the exact user-facing reasons from spec D2 while keeping
//! the pure action rows usable by Start and HyperSearch.

use std::sync::atomic::{AtomicU64, Ordering};

use openotch_platform::search::{
    ActionEntry, ActionId, ActionTarget, CatalogLauncher, HitKind, SearchActionKind, SearchHit,
};

use super::commands;

/// Reason used when an action row has no capability reason at all.
pub const GENERIC_UNAVAILABLE_REASON: &str = "This action is unavailable";

/// Process-global action id sequence shared by every search surface.
///
/// Start search, HyperSearch and every reopened overlay allocate from this one
/// counter, so the action worker's stale-id guard never rejects a fresh action
/// after an overlay closes and opens again.
static NEXT_ACTION_ID: AtomicU64 = AtomicU64::new(0);

/// Allocate the next process-global monotonic action id, never zero.
#[must_use]
pub fn next_action_id() -> ActionId {
    let value = NEXT_ACTION_ID
        .fetch_add(1, Ordering::Relaxed)
        .saturating_add(1);
    ActionId(if value == 0 { 1 } else { value })
}

/// The human-readable kind label shown in the action pane.
#[must_use]
pub const fn kind_label(kind: HitKind) -> &'static str {
    match kind {
        HitKind::App | HitKind::RecentApp => "Application",
        HitKind::Setting => "Setting",
        HitKind::File | HitKind::RecentFile => "File",
        HitKind::Folder => "Folder",
        HitKind::Bookmark => "Bookmark",
        HitKind::Web => "Web",
    }
}

/// The kind label for one hit, distinguishing synthesized quick commands.
#[must_use]
pub fn hit_kind_label(hit: &SearchHit) -> &'static str {
    commands::quick_hit_kind_label(hit).unwrap_or_else(|| kind_label(hit.kind))
}

/// The stable action key used for element keys and tests.
#[must_use]
pub const fn action_key(action: SearchActionKind) -> &'static str {
    match action {
        SearchActionKind::Open => "open",
        SearchActionKind::RunAsAdmin => "run-as-admin",
        SearchActionKind::Reveal => "reveal",
        SearchActionKind::PinToDock => "pin-to-dock",
        SearchActionKind::PinToStart => "pin-to-start",
        SearchActionKind::Uninstall => "uninstall",
        SearchActionKind::CopyPath => "copy-path",
    }
}

/// The spec action-pane row order.
#[must_use]
pub const fn action_order(action: SearchActionKind) -> u8 {
    match action {
        SearchActionKind::Open => 0,
        SearchActionKind::RunAsAdmin => 1,
        SearchActionKind::Reveal => 2,
        SearchActionKind::PinToDock => 3,
        SearchActionKind::Uninstall => 4,
        SearchActionKind::PinToStart => 5,
        SearchActionKind::CopyPath => 6,
    }
}

/// The default label for an app row synthesized when a hit omitted it.
const fn default_label(action: SearchActionKind) -> &'static str {
    match action {
        SearchActionKind::Open => "Open",
        SearchActionKind::RunAsAdmin => "Run as administrator",
        SearchActionKind::Reveal => "Reveal in Explorer",
        SearchActionKind::PinToDock => "Pin to Dock",
        SearchActionKind::PinToStart => "Pin to Start",
        SearchActionKind::Uninstall => "Uninstall",
        SearchActionKind::CopyPath => "Copy path",
    }
}

/// The default keyboard hint for a row synthesized when a hit omitted it.
const fn default_hint(action: SearchActionKind) -> Option<&'static str> {
    match action {
        SearchActionKind::Open => Some("Enter"),
        SearchActionKind::RunAsAdmin => Some("Ctrl+Shift+Enter"),
        SearchActionKind::Reveal => Some("Ctrl+Enter"),
        SearchActionKind::PinToDock
        | SearchActionKind::PinToStart
        | SearchActionKind::Uninstall
        | SearchActionKind::CopyPath => None,
    }
}

fn is_app_kind(kind: HitKind) -> bool {
    matches!(kind, HitKind::App | HitKind::RecentApp)
}

fn normalize_entry(mut entry: ActionEntry) -> ActionEntry {
    if entry.action == SearchActionKind::Uninstall {
        entry.enabled = true;
        entry.reason = None;
        entry.label = default_label(entry.action);
        entry.hint = None;
    }
    if !entry.enabled && entry.reason.is_none() {
        entry.reason = Some(GENERIC_UNAVAILABLE_REASON.to_owned());
    }
    if entry.enabled {
        entry.reason = None;
    }
    entry
}

fn synthesized(action: SearchActionKind) -> ActionEntry {
    ActionEntry {
        action,
        label: default_label(action),
        hint: default_hint(action),
        enabled: true,
        reason: None,
    }
}

/// The normalized action rows for one hit in spec order.
///
/// Pin to Start toggles Openotch's own Start list and Uninstall opens the
/// shared confirmation dialog. Both rows are enabled for every app hit and
/// synthesized when a caller supplied a partial list; non-app hits never carry
/// them.
#[must_use]
pub fn normalized_actions(hit: &SearchHit) -> Vec<ActionEntry> {
    let show_copy_path = matches!(
        hit.kind,
        HitKind::File | HitKind::Folder | HitKind::RecentFile
    ) || commands::is_quick_command_hit(hit);
    let mut actions: Vec<ActionEntry> = hit
        .actions
        .iter()
        .filter(|entry| {
            if entry.action == SearchActionKind::CopyPath && !show_copy_path {
                return false;
            }
            match entry.action {
                SearchActionKind::PinToStart | SearchActionKind::Uninstall => is_app_kind(hit.kind),
                _ => entry.enabled,
            }
        })
        .cloned()
        .map(normalize_entry)
        .collect();
    if is_app_kind(hit.kind) {
        for required in [SearchActionKind::PinToStart, SearchActionKind::Uninstall] {
            if !actions.iter().any(|entry| entry.action == required) {
                actions.push(normalize_entry(synthesized(required)));
            }
        }
    }
    actions.sort_by_key(|entry| action_order(entry.action));
    actions
}

/// One normalized action row for `action`, when the hit carries it.
#[must_use]
pub fn action_entry(hit: &SearchHit, action: SearchActionKind) -> Option<ActionEntry> {
    normalized_actions(hit)
        .into_iter()
        .find(|entry| entry.action == action)
}

/// Whether `action` can run for `hit` now.
#[must_use]
pub fn action_available(hit: &SearchHit, action: SearchActionKind) -> bool {
    action_entry(hit, action).is_some_and(|entry| entry.enabled)
}

/// The user-facing reason an action is disabled, or a generic sentence when
/// the hit does not carry the row at all.
#[must_use]
pub fn action_reason(hit: &SearchHit, action: SearchActionKind) -> String {
    if let Some(entry) = action_entry(hit, action) {
        if entry.enabled {
            return String::new();
        }
        return entry
            .reason
            .unwrap_or_else(|| GENERIC_UNAVAILABLE_REASON.to_owned());
    }
    match action {
        SearchActionKind::Reveal => String::from("This result has no file location to reveal"),
        SearchActionKind::RunAsAdmin => {
            String::from("Run as administrator is only available for executable-like targets")
        }
        SearchActionKind::CopyPath => String::from("This item has no file path to copy"),
        SearchActionKind::PinToDock => String::from("This item cannot be pinned to the dock"),
        SearchActionKind::PinToStart => String::from("This item cannot be pinned to Start"),
        SearchActionKind::Uninstall => String::from("This item cannot be uninstalled"),
        SearchActionKind::Open => String::from("This result cannot be opened"),
    }
}

/// The first enabled action in spec order, used when Tab enters the pane.
#[must_use]
pub fn first_enabled_action(hit: &SearchHit) -> Option<SearchActionKind> {
    normalized_actions(hit)
        .into_iter()
        .find(|entry| entry.enabled)
        .map(|entry| entry.action)
}

/// The path a Copy path request should put on the clipboard.
#[must_use]
pub fn copy_path(hit: &SearchHit) -> Option<String> {
    match &hit.target {
        ActionTarget::File { path } | ActionTarget::Folder { path } => Some(path.clone()),
        ActionTarget::App { launcher, .. } => match launcher {
            CatalogLauncher::Exe(path) | CatalogLauncher::Shortcut(path) => {
                Some(path.to_string_lossy().into_owned())
            }
            CatalogLauncher::Aumid(_) => None,
        },
        ActionTarget::Setting { .. } | ActionTarget::Bookmark { .. } | ActionTarget::Web { .. } => {
            None
        }
    }
}

/// The page and row a settings hit opens, when the target is a setting.
#[must_use]
pub fn settings_target(hit: &SearchHit) -> Option<(String, String)> {
    match &hit.target {
        ActionTarget::Setting { page, row } => Some((page.clone(), row.clone())),
        _ => None,
    }
}

/// The action label for one kind from the hit's own row.
#[must_use]
pub fn action_label(hit: &SearchHit, action: SearchActionKind) -> String {
    hit.actions
        .iter()
        .find(|entry| entry.action == action)
        .map_or_else(
            || default_label(action).to_owned(),
            |entry| entry.label.to_owned(),
        )
}
use openotch_ui::rune::{El, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, SearchTokens};
use openotch_ui::{icons, tokens};

use super::results;
use super::state::{SearchPane, SearchUiEvent, SearchUiState};
use super::surface::SearchSurface;

/// The content height of the action pane for the selected hit.
pub(crate) fn action_pane_height(ui: &SearchUiState, search: &SearchTokens, toggled: bool) -> f32 {
    let Some(hit) = ui.selected_hit() else {
        return search.empty_height;
    };
    let actions = normalized_actions(hit);
    let mut total = search.pane_padding_y * 2.0 + search.header_height;
    if toggled {
        total += search.action_row + search.row_gap;
    }
    if !actions.is_empty() {
        let count = actions.len() as f32;
        total += search.row_gap + count * search.action_row + (count - 1.0) * search.action_gap;
    }
    total
}

/// Build the shared action pane for the selected hit.
pub(crate) fn action_pane<S: SearchSurface>(
    state: &S,
    bar: &BarTokens,
    search: &SearchTokens,
    toggled: bool,
) -> El {
    let ui = state.search_ui();
    let mut pane = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("search-actions-pane")
        .role("group")
        .label_static("Actions")
        .gap(search.row_gap)
        .px(search.pane_padding)
        .py(search.pane_padding_y)
        .fill(search.pane_fill);
    if let Some(reason) = ui.phase.unavailable_reason() {
        return pane.child(placeholder(
            bar,
            search,
            format!("Search is unavailable: {reason}"),
        ));
    }
    let Some(hit) = ui.selected_hit() else {
        return pane.child(placeholder(
            bar,
            search,
            String::from("Select a result to see actions"),
        ));
    };
    if toggled {
        pane = pane.child(back_target(state, bar, search));
    }
    let pinned = match &hit.target {
        openotch_platform::search::ActionTarget::App { id, .. } => ui.is_pinned(id),
        _ => false,
    };
    let mut title_row = row().w_full().items_center().gap(search.icon_gap).child(
        text(hit.title.clone())
            .font(search.action_text)
            .color(bar.text)
            .key("search-action-title")
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
    );
    if pinned {
        title_row = title_row.child(
            text(String::from("Pinned"))
                .font(search.kind_text)
                .color(search.focus_ring_color.unwrap_or(bar.accent))
                .key("search-pin-indicator"),
        );
    }
    let mut meta_col = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(search.meta_gap)
        .child(title_row)
        .child(
            text(hit_kind_label(hit).to_owned())
                .font(search.kind_text)
                .color(bar.text_secondary)
                .key("search-action-kind")
                .truncate(),
        );
    if !hit.subtitle.trim().is_empty() {
        meta_col = meta_col.child(
            text(hit.subtitle.clone())
                .font(search.hit_meta_text)
                .color(bar.text_secondary)
                .key("search-action-meta")
                .truncate(),
        );
    }
    pane = pane.child(
        row()
            .w_full()
            .h(search.header_height)
            .items_center()
            .gap(search.icon_gap)
            .key("search-action-header")
            .child(results::hit_icon(state, hit, bar, search.action_art))
            .child(meta_col),
    );
    let actions_list = normalized_actions(hit);
    if actions_list.is_empty() {
        pane = pane.child(placeholder(
            bar,
            search,
            String::from("No actions for this result"),
        ));
    } else {
        let mut list = col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(search.action_gap)
            .key("search-actions-list")
            .scroll(openotch_ui::rune::ScrollSpec::default())
            .scroll_edge_fade(tokens::PANEL_SCROLL_FADE);
        for entry in actions_list {
            list = list.child(action_row(state, bar, search, hit, entry));
        }
        pane = pane.child(list);
    }
    pane
}

fn placeholder(bar: &BarTokens, search: &SearchTokens, note: String) -> El {
    el().w_full()
        .grow(1.0)
        .min_h(search.empty_height)
        .center()
        .child(
            text(note)
                .font(search.empty_text)
                .color(bar.text_secondary)
                .align(openotch_ui::rune::Align::Center),
        )
}

fn back_target<S: SearchSurface>(state: &S, bar: &BarTokens, search: &SearchTokens) -> El {
    let focused = state.search_ui().pane == SearchPane::Actions;
    let mut target = row()
        .w_full()
        .h(search.action_row)
        .key("search-actions-back")
        .radius(search.row_radius)
        .px(search.row_padding)
        .gap(search.icon_gap)
        .items_center()
        .hit()
        .role("button")
        .label_static("Back to results")
        .help("Back to results")
        .focusable(true)
        .hover(search.hover_fill)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut S| {
            s.apply_surface_event(SearchUiEvent::SetPane(SearchPane::Results));
        })
        .child(icon(&icons::CHEVRON_LEFT, search.action_icon).color(bar.text_secondary))
        .child(
            text(String::from("Back"))
                .font(search.action_text)
                .color(bar.text),
        );
    if focused {
        target = target.border(
            search.focus_ring,
            search.focus_ring_color.unwrap_or(bar.accent),
        );
    }
    target
}

fn action_row<S: SearchSurface>(
    state: &S,
    bar: &BarTokens,
    search: &SearchTokens,
    hit: &openotch_platform::search::SearchHit,
    entry: openotch_platform::search::ActionEntry,
) -> El {
    let ui = state.search_ui();
    let pending = entry.action == SearchActionKind::Uninstall
        && ui.pending_action.as_ref().is_some_and(|pending| {
            pending.hit_id == hit.id && pending.action == SearchActionKind::Uninstall
        });
    let focused = ui.pane == SearchPane::Actions && ui.action_focus == Some(entry.action);
    let pending_percent = if pending {
        ui.pending_action
            .as_ref()
            .and_then(|pending| pending.progress)
    } else {
        None
    };
    let label = if pending {
        format!("Removing {}...", super::confirm::app_display_name(hit))
    } else {
        entry.label.to_owned()
    };
    let accessible = match pending_percent {
        Some(percent) => format!("{label} {percent}%"),
        None => label.clone(),
    };
    let key = format!("search-action-{}", action_key(entry.action));
    if !entry.enabled {
        let reason = entry
            .reason
            .clone()
            .unwrap_or_else(|| GENERIC_UNAVAILABLE_REASON.to_owned());
        let ink = bar.text_secondary.alpha(search.disabled_alpha);
        return row()
            .w_full()
            .h(search.action_row)
            .key(key)
            .radius(search.row_radius)
            .px(search.row_padding)
            .items_center()
            .role("button")
            .disabled(true)
            .label(format!("{label}: {reason}"))
            .help(reason.clone())
            .focusable(false)
            .child(
                text(format!("{label} \u{2014} {reason}"))
                    .font(search.action_reason_text)
                    .color(ink)
                    .w_full()
                    .min_w(0.0)
                    .wrap(),
            );
    }
    let mut content = col().grow(1.0).min_w(0.0).gap(search.meta_gap).child(
        text(label.clone())
            .font(search.action_text)
            .color(bar.text)
            .truncate(),
    );
    if let Some(percent) = pending_percent {
        content = content.child(
            text(format!("{percent}%"))
                .font(search.footer_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    } else if let Some(hint) = entry.hint {
        content = content.child(
            text(hint.to_owned())
                .font(search.footer_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    let mut action = row()
        .w_full()
        .h(search.action_row)
        .key(key)
        .radius(search.row_radius)
        .px(search.row_padding)
        .items_center()
        .fill(if focused {
            search.focus_fill
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(accessible.clone())
        .help(accessible)
        .focusable(true)
        .hover(search.hover_fill)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut S| {
            s.apply_surface_event(SearchUiEvent::SelectAction(entry.action));
        })
        .child(content);
    if focused {
        action = action.border(
            search.focus_ring,
            search.focus_ring_color.unwrap_or(bar.accent),
        );
    }
    action
}
