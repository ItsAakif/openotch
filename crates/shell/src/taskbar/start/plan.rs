//! Start's Home planner and Recommended source resolution.
//!
//! The planner reads the runtime room and only the panel tokens: the pinned
//! grid fills what fits after the capped Recommended rows, and a "more" line
//! appears only while slack remains. The CapToRoom planner keeps its capped
//! two-block arithmetic unchanged.

use openotch_platform::taskbar::AppId;
use openotch_ui::theme::{PanelTokens, StartPlanKind};

use super::super::BarState;
use super::super::panels::PanelRoom;

/// Which source launches and draws one resolved Start pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartPinSource {
    /// A catalog entry, launched through the catalog worker.
    Catalog,
    /// A running-roster entry, activated by snapshot index.
    Running(usize),
}

/// One persisted Start pin resolved against the catalog and running roster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StartPin {
    /// Stable app identity as persisted.
    pub id: AppId,
    /// Catalog-preferred display name.
    pub name: String,
    /// Which source launches this pin.
    pub source: StartPinSource,
}

/// Resolve `state.start_pins` in pin order, hiding ids absent from both lists.
///
/// Catalog entries win over the running roster for the same id because the
/// catalog owns the installed launcher; otherwise a running roster entry
/// activates its first window. Duplicates and unknown ids never draw a cell.
pub(crate) fn resolve_start_pins(state: &BarState) -> Vec<StartPin> {
    let mut pins: Vec<StartPin> = Vec::with_capacity(state.start_pins.len());
    for id in &state.start_pins {
        if pins.iter().any(|pin| &pin.id == id) {
            continue;
        }
        if let Some(entry) = state.catalog.entry_by_id(id) {
            pins.push(StartPin {
                id: id.clone(),
                name: entry.name.clone(),
                source: StartPinSource::Catalog,
            });
        } else if let Some(index) = state
            .apps
            .snapshot
            .apps
            .iter()
            .position(|app| &app.id == id)
        {
            let app = &state.apps.snapshot.apps[index];
            pins.push(StartPin {
                id: id.clone(),
                name: app.name.clone(),
                source: StartPinSource::Running(index),
            });
        }
    }
    pins
}

/// Where Recommended's rows come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RecentFeed {
    /// Recent files from the recent-files snapshot, by entry count.
    Files(usize),
    /// Running unpinned apps, by snapshot index, when no snapshot exists.
    Apps(Vec<usize>),
    /// The snapshot failed; the row names the honest reason.
    Unavailable(String),
    /// No recent files and no running fallback.
    Empty,
}

/// Resolve Recommended's source without inventing data.
pub(super) fn recent_feed(state: &BarState) -> RecentFeed {
    if let Some(reason) = state
        .recent
        .error
        .clone()
        .or_else(|| state.recent.snapshot.unavailable.clone())
    {
        return RecentFeed::Unavailable(reason);
    }
    if !state.recent.is_empty() {
        return RecentFeed::Files(state.recent.snapshot.entries.len());
    }
    let apps = state.apps.recent_indices();
    if apps.is_empty() {
        RecentFeed::Empty
    } else {
        RecentFeed::Apps(apps)
    }
}

/// How many Recommended rows exist for the planner.
pub(super) fn recent_count(state: &BarState) -> usize {
    match recent_feed(state) {
        RecentFeed::Files(count) => count,
        RecentFeed::Apps(indices) => indices.len(),
        RecentFeed::Unavailable(_) | RecentFeed::Empty => 0,
    }
}

/// One planned Home page: the apps drawn, the apps reported and the height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StartPlan {
    /// Pinned cells drawn.
    pub pinned_shown: usize,
    /// Pinned apps the more line reports.
    pub pinned_more: usize,
    /// Recent cells drawn.
    pub recent_shown: usize,
    /// Recent apps the more line reports.
    pub recent_more: usize,
    /// The whole panel height the plan needs, in points.
    pub height: f32,
    /// Whether the pinned more line fits in the room.
    pub pinned_more_line: bool,
    /// Whether the recent more line fits in the room.
    pub recent_more_line: bool,
}

/// The panel chrome above and below the Home body.
pub(super) fn home_chrome(panel: &PanelTokens) -> f32 {
    panel.padding * 2.0
        + panel.start_header
        + panel.gap
        + panel.field
        + panel.gap
        + panel.gap
        + panel.start_footer
}

/// The Material legacy Home body for the rows the plan draws.
fn home_body(
    panel: &PanelTokens,
    pinned_shown: usize,
    pinned_more: usize,
    recent_shown: usize,
    recent_more: usize,
) -> f32 {
    let pinned_cols = panel.grid_columns.max(1);
    let pinned_rows = pinned_shown.div_ceil(pinned_cols);
    let pinned_content = if pinned_shown == 0 && pinned_more == 0 {
        panel.empty
    } else if pinned_shown == 0 {
        0.0
    } else {
        pinned_rows as f32 * panel.grid_cell + pinned_rows.saturating_sub(1) as f32 * panel.grid_gap
    };
    let recent_cols = panel.recent_columns.max(1);
    let recent_rows = recent_shown.div_ceil(recent_cols);
    let recent_content = if recent_shown == 0 && recent_more == 0 {
        panel.empty
    } else if recent_shown == 0 {
        0.0
    } else {
        recent_rows as f32 * panel.recent_height
            + recent_rows.saturating_sub(1) as f32 * panel.recent_row_gap
    };
    let mut total = panel.section;
    let mut add = |height: f32| {
        total += panel.gap + height;
    };
    add(pinned_content);
    if pinned_more > 0 {
        add(panel.more_height);
    }
    add(panel.section);
    add(recent_content);
    if recent_more > 0 {
        add(panel.more_height);
    }
    total
}

/// The iOS ShowAllThenClamp body: every row drawn, exact content height.
fn all_rows_body(panel: &PanelTokens, pinned: usize, recent: usize) -> f32 {
    let pinned_rows = pinned.div_ceil(panel.grid_columns.max(1)).max(1);
    let recent_rows = recent.div_ceil(panel.recent_columns.max(1)).max(1);
    panel.section
        + panel.gap
        + pinned_rows as f32 * panel.grid_cell
        + pinned_rows.saturating_sub(1) as f32 * panel.grid_gap
        + panel.gap
        + panel.section
        + panel.gap
        + recent_rows as f32 * panel.recent_height
        + recent_rows.saturating_sub(1) as f32 * panel.recent_row_gap
}

/// Plan the Home page and its height for one roster and panel value.
#[must_use]
pub(crate) fn start_plan(
    pinned_count: usize,
    recent_count: usize,
    panel: &PanelTokens,
    room: PanelRoom,
) -> StartPlan {
    match panel.start_plan {
        StartPlanKind::FillRoom => fill_room_plan(pinned_count, recent_count, panel, room),
        StartPlanKind::ShowAllThenClamp => {
            let max_height = room.height.max(panel.start_min_height);
            let height = (home_chrome(panel) + all_rows_body(panel, pinned_count, recent_count))
                .clamp(panel.start_min_height, max_height);
            StartPlan {
                pinned_shown: pinned_count,
                pinned_more: 0,
                recent_shown: recent_count,
                recent_more: 0,
                height,
                pinned_more_line: false,
                recent_more_line: false,
            }
        }
        StartPlanKind::CapToRoom => {
            let max_height = room.height.max(panel.start_min_height);
            let pinned_shown = pinned_count.min(panel.grid_columns);
            let pinned_more = pinned_count - pinned_shown;
            let mut recent_shown = recent_count.min(panel.recent_columns * panel.recent_rows_max);
            let mut recent_more = recent_count - recent_shown;
            let max_body = (max_height - home_chrome(panel)).max(0.0);
            let mut body = home_body(panel, pinned_shown, pinned_more, recent_shown, recent_more);
            while body > max_body && recent_shown > 0 {
                recent_shown = recent_shown.saturating_sub(panel.recent_columns);
                recent_more = recent_count - recent_shown;
                body = home_body(panel, pinned_shown, pinned_more, recent_shown, recent_more);
            }
            let height = (home_chrome(panel) + body).clamp(panel.start_min_height, max_height);
            StartPlan {
                pinned_shown,
                pinned_more,
                recent_shown,
                recent_more,
                height,
                pinned_more_line: pinned_more > 0,
                recent_more_line: recent_more > 0,
            }
        }
    }
}

/// The full-panel iOS planner: cap Recommended at three rows, fill the rest
/// with pinned grid rows, then add more lines only while slack remains.
fn fill_room_plan(
    pinned_count: usize,
    recent_count: usize,
    panel: &PanelTokens,
    room: PanelRoom,
) -> StartPlan {
    let max_height = room.height.max(panel.start_min_height);
    let chrome = home_chrome(panel);
    let max_body = (max_height - chrome).max(0.0);
    let cols = panel.grid_columns.max(1);
    let recent_cols = panel.recent_columns.max(1);
    let recent_cap = recent_cols.saturating_mul(panel.recent_rows_max);
    let mut recent_shown = recent_count.min(recent_cap);
    let fixed = panel.section * 2.0 + panel.gap * 3.0;
    loop {
        let recent_rows = recent_shown.div_ceil(recent_cols);
        let recent_block = recent_block_height(panel, recent_shown, recent_rows);
        let available = max_body - fixed - recent_block;
        let mut rows = 0usize;
        if pinned_count > 0 && panel.grid_cell > 0.0 && available >= panel.grid_cell {
            let pitch = panel.grid_cell + panel.grid_gap;
            rows = ((available + panel.grid_gap) / pitch).floor().max(0.0) as usize;
        }
        let max_pinned_rows = pinned_count.div_ceil(cols);
        rows = rows.min(max_pinned_rows);
        if pinned_count > 0 && rows == 0 && recent_shown > 0 && recent_rows > 0 {
            let next = recent_shown.saturating_sub(recent_cols);
            let next_rows = next.div_ceil(recent_cols);
            let next_block = recent_block_height(panel, next, next_rows);
            if next > 0 || next_block < recent_block {
                recent_shown = next;
                continue;
            }
        }
        let pinned_shown = if pinned_count == 0 {
            0
        } else {
            (rows * cols).min(pinned_count)
        };
        let pinned_block = if rows == 0 {
            panel.empty
        } else {
            rows as f32 * panel.grid_cell + rows.saturating_sub(1) as f32 * panel.grid_gap
        };
        let base_body = fixed + pinned_block + recent_block;
        if base_body > max_body && recent_shown > 0 && (pinned_count == 0 || rows > 0) {
            recent_shown = recent_shown.saturating_sub(recent_cols);
            continue;
        }
        let pinned_more = pinned_count.saturating_sub(pinned_shown);
        let recent_more = recent_count.saturating_sub(recent_shown);
        let mut body = base_body;
        let more_cost = panel.gap + panel.more_height;
        let mut pinned_more_line = false;
        let mut recent_more_line = false;
        if pinned_more > 0 && body + more_cost <= max_body {
            body += more_cost;
            pinned_more_line = true;
        }
        if recent_more > 0 && body + more_cost <= max_body {
            body += more_cost;
            recent_more_line = true;
        }
        let height = (chrome + body).clamp(panel.start_min_height, max_height);
        return StartPlan {
            pinned_shown,
            pinned_more,
            recent_shown,
            recent_more,
            height,
            pinned_more_line,
            recent_more_line,
        };
    }
}

/// One Recommended block's height for a row count.
fn recent_block_height(panel: &PanelTokens, shown: usize, rows: usize) -> f32 {
    if shown == 0 {
        panel.empty
    } else {
        rows as f32 * panel.recent_height + rows.saturating_sub(1) as f32 * panel.recent_row_gap
    }
}
