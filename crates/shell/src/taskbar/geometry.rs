//! Pure bar geometry: every rect, capacity and magnification curve.
//!
//! The module deliberately imports no Rune, Win32 or I/O type. A view supplies
//! the display bounds and the theme's measured metrics, and receives a
//! [`BarFrame`] it can paint without re-deriving a flex guess. The same value is
//! the single source of truth for centring, tray placement, overflow capacity
//! and the iOS magnification curve.
//!
//! Conventions: all values are device-independent points, the display is
//! display-local (`bounds` starts at zero), and rectangles use exclusive
//! right/bottom edges.

use openotch_ui::tokens;

/// A point-space rectangle with exclusive right and bottom edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width; never negative in a laid-out frame.
    pub width: f32,
    /// Height; never negative in a laid-out frame.
    pub height: f32,
}

impl Rect {
    /// A rectangle from the top-left corner and size.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The exclusive right edge.
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// The exclusive bottom edge.
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// The horizontal midpoint.
    #[must_use]
    pub fn center_x(self) -> f32 {
        self.x + self.width / 2.0
    }

    /// The vertical midpoint.
    #[must_use]
    pub fn center_y(self) -> f32 {
        self.y + self.height / 2.0
    }

    /// Whether every value is finite and the size is non-negative.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }

    /// Whether two rectangles share a positive area.
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        self.width > 0.0
            && self.height > 0.0
            && other.width > 0.0
            && other.height > 0.0
            && self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// A width and height in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// Width in points.
    pub width: f32,
    /// Height in points.
    pub height: f32,
}

/// The monitor a bar draws on, in display-local device-independent points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MonitorFrame {
    /// The monitor bounds, starting at zero.
    pub bounds: Rect,
    /// The monitor work area, starting at zero.
    pub work_area: Rect,
    /// The monitor scale (`1.0` = 100%).
    pub scale: f32,
    /// Whether this is the primary display.
    pub primary: bool,
}

/// The widths of the Start and Search controls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControlWidths {
    /// Start target width.
    pub start: f32,
    /// Search target width.
    pub search: f32,
    /// Gap between the two controls.
    pub gap: f32,
}

impl ControlWidths {
    /// The full control run width.
    ///
    /// The gap only exists when the search affordance has a width: a hidden
    /// search contributes neither a tile nor a trailing gap.
    #[must_use]
    pub fn total(self) -> f32 {
        if self.search > 0.0 {
            self.start + self.gap + self.search
        } else {
            self.start
        }
    }
}

/// The running/foreground indicator geometry, kept for the view.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StateMetrics {
    /// Running indicator width.
    pub running_width: f32,
    /// Running indicator height.
    pub running_height: f32,
    /// Distance from the tile bottom.
    pub inset: f32,
}

/// The measured theme metrics the geometry consumes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarMetrics {
    /// The full band height.
    pub band: f32,
    /// One app tile or chip size.
    pub tile: Size,
    /// Program icon or artwork size.
    pub icon: f32,
    /// Outer body radius.
    pub radius: f32,
    /// Leading/trailing gutter.
    pub gutter: f32,
    /// Margin below the band.
    pub bottom_margin: f32,
    /// Start and Search widths.
    pub control_widths: ControlWidths,
    /// The measured tray run width, including its own padding.
    pub tray_width: f32,
    /// Gap between app tiles.
    pub app_gap: f32,
    /// Running/foreground indicator geometry.
    pub state: StateMetrics,
}

/// How the leading controls and the app cluster share the band.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClusterLayout {
    /// Start, Search and the apps form one cluster centred on the display.
    #[default]
    Centered,
    /// Start and Search pin to the leading edge; the apps centre.
    Split,
}

/// Everything the layout needs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutInput {
    /// The monitor and its scale.
    pub monitor: MonitorFrame,
    /// The theme's measured metrics.
    pub metrics: BarMetrics,
    /// Which cluster arrangement to use.
    pub layout: ClusterLayout,
    /// The number of roster entries.
    pub roster: usize,
    /// Whether this display owns the tray indicators.
    pub tray: bool,
}

/// The final rectangles a view paints.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarFrame {
    /// The full-width body band.
    pub body: Rect,
    /// The Start/Search run (inside the cluster when centered).
    pub controls: Rect,
    /// The whole visible cluster, including controls when centered.
    pub cluster: Rect,
    /// The app targets only.
    pub apps: Rect,
    /// The tray run, flush right when present.
    pub tray: Rect,
    /// The overflow affordance above the body, when the roster overflows.
    pub overflow: Option<Rect>,
    /// App slots actually drawn before the overflow button.
    pub visible_slots: usize,
    /// Apps that live only in the overflow flyout.
    pub overflow_slots: usize,
}

/// The display-local window rect that pins a surface to the monitor's physical
/// bottom edge.
///
/// `display` is the monitor's full size in physical pixels and `scale` its DPI
/// scale, so the result is in the display-local logical points
/// `OverlayPlacement::Rect` expects. It deliberately ignores the work area: the
/// replacing bar's own AppBar reservation shrinks that area, so an
/// `OverlayPlacement::Edge` bottom anchor would lift the surface above the strip
/// it reserved instead of sitting on the monitor edge.
#[must_use]
pub fn bottom_window_rect(display: (u32, u32), scale: f32, width: f32, height: f32) -> Rect {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let logical_width = (display.0 as f32 / scale).max(1.0);
    let logical_height = (display.1 as f32 / scale).max(1.0);
    let width = non_negative(width).clamp(1.0, logical_width);
    let height = non_negative(height).clamp(1.0, logical_height);
    Rect::new(
        ((logical_width - width) / 2.0).max(0.0),
        (logical_height - height).max(0.0),
        width,
        height,
    )
}

/// The adaptive island overlay height for one display's logical height.
///
/// The three-island dock keeps its 540 pt floor on short displays and grows to
/// the 744 pt maximum on 100%/125% displays, so panels get the room the display
/// actually has without resizing the overlay when a flyout opens. A non-finite
/// or non-positive height falls back to the 540 pt legacy default.
#[must_use]
pub fn island_window_height(logical_h: f32) -> f32 {
    if !logical_h.is_finite() || logical_h <= 0.0 {
        return tokens::BAR_ISLAND_WINDOW_HEIGHT;
    }
    logical_h.clamp(
        tokens::BAR_ISLAND_WINDOW_HEIGHT,
        tokens::BAR_ISLAND_WINDOW_HEIGHT_MAX,
    )
}

/// The display the body occupies, minus the bottom margin.
#[must_use]
pub fn body_rect(input: &LayoutInput) -> Rect {
    let bounds = sanitize(input.monitor.bounds);
    let band = non_negative(input.metrics.band);
    let margin = non_negative(input.metrics.bottom_margin);
    Rect::new(
        bounds.x,
        (bounds.bottom() - margin - band).max(bounds.y),
        bounds.width,
        band.min(bounds.height),
    )
}

/// The largest number of app slots the free centre band fits.
///
/// The tray is measured from the theme, not from a hardcoded reserve, and the
/// cluster is never allowed to use the tray's pixels. A roster smaller than the
/// capacity is not inflated.
#[must_use]
pub fn capacity(input: &LayoutInput) -> usize {
    let body = body_rect(input);
    let metrics = sanitized_metrics(input.metrics);
    let tray = if input.tray {
        metrics.tray_width.min(body.width)
    } else {
        0.0
    };
    let leading = metrics.gutter;
    let trailing =
        (body.width - metrics.gutter - tray - if input.tray { metrics.app_gap } else { 0.0 })
            .max(leading);
    let controls = metrics.control_widths.total() + metrics.app_gap;
    let available = (trailing - leading - controls).max(0.0);
    let slot = metrics.tile.width + metrics.app_gap;
    if slot <= 0.0 || available + f32::EPSILON < metrics.tile.width {
        return 0;
    }
    let slots = ((available + metrics.app_gap) / slot).floor();
    if !slots.is_finite() || slots < 1.0 {
        0
    } else {
        slots as usize
    }
}

/// Lay out the body, controls, app cluster, tray and overflow button.
///
/// The cluster is centred on `bounds.center_x` when there is room. Collision
/// with the tray or the leading gutter shifts it by the minimum distance; the
/// capacity is reduced first, so a shift never creates an overlap.
#[must_use]
pub fn layout(input: &LayoutInput) -> BarFrame {
    let body = body_rect(input);
    let metrics = sanitized_metrics(input.metrics);
    let roster = input.roster;
    let cap = capacity(input);

    let (visible_slots, overflow_slots) = if roster == 0 {
        (0, 0)
    } else if cap == 0 {
        (0, roster)
    } else if roster <= cap {
        (roster, 0)
    } else {
        (cap.saturating_sub(1), roster - cap.saturating_sub(1))
    };

    let tray_width = if input.tray {
        metrics.tray_width.min(body.width)
    } else {
        0.0
    };
    let tray = Rect::new(
        (body.right() - metrics.gutter - tray_width).max(body.x),
        body.y,
        tray_width,
        body.height,
    );
    let tray_left = if input.tray {
        tray.x - metrics.app_gap
    } else {
        body.right() - metrics.gutter
    };

    let visible_tiles = if cap == 0 {
        0
    } else {
        visible_slots + usize::from(overflow_slots > 0)
    };
    let apps_width = if visible_tiles == 0 {
        0.0
    } else {
        visible_tiles as f32 * metrics.tile.width
            + visible_tiles.saturating_sub(1) as f32 * metrics.app_gap
    };

    let controls_width = metrics.control_widths.total();
    let cluster_width = match input.layout {
        ClusterLayout::Centered if visible_tiles > 0 => {
            controls_width + metrics.app_gap + apps_width
        }
        ClusterLayout::Centered => controls_width,
        ClusterLayout::Split => apps_width,
    };
    let cluster_height = metrics.band.min(body.height);
    let cluster_y = (body.bottom() - cluster_height).max(body.y);

    let min_x = match input.layout {
        ClusterLayout::Centered => body.x + metrics.gutter,
        ClusterLayout::Split => body.x + metrics.gutter + controls_width + metrics.app_gap,
    };
    let max_x = (tray_left - cluster_width).max(body.x + metrics.gutter);
    let preferred = match input.layout {
        ClusterLayout::Centered => body.center_x() - cluster_width / 2.0,
        ClusterLayout::Split => body.center_x() - cluster_width / 2.0,
    };
    let cluster_x = if max_x < min_x {
        min_x
    } else {
        preferred.clamp(min_x, max_x)
    };
    let cluster = Rect::new(cluster_x, cluster_y, cluster_width, cluster_height);

    let controls = match input.layout {
        ClusterLayout::Centered => {
            let width = controls_width.min(cluster.width);
            Rect::new(cluster.x, cluster.y, width, cluster.height)
        }
        ClusterLayout::Split => {
            let width = controls_width.min(body.width - metrics.gutter * 2.0);
            Rect::new(body.x + metrics.gutter, cluster_y, width, cluster.height)
        }
    };

    let apps_x = match input.layout {
        ClusterLayout::Centered => cluster.x + controls.width + metrics.app_gap,
        ClusterLayout::Split => cluster.x,
    };
    let apps = Rect::new(
        apps_x.min(body.right()),
        cluster_y,
        apps_width.min((body.right() - apps_x).max(0.0)),
        cluster.height,
    );

    let overflow = (overflow_slots > 0).then(|| {
        let width = metrics.tile.width.min(body.width);
        Rect::new(
            (body.right() - metrics.gutter - width).max(body.x),
            (body.y - metrics.app_gap - metrics.tile.height).max(input.monitor.bounds.y),
            width,
            metrics.tile.height,
        )
    });

    BarFrame {
        body,
        controls,
        cluster,
        apps,
        tray,
        overflow,
        visible_slots,
        overflow_slots,
    }
}

/// Apple's expired Dock cosine falloff, flat at the tile centre and edge.
///
/// `W = 2 * tile`; the scale is `S` at the pointer, eases to `1` at the outer
/// edge, and is exactly `1` outside the influence band.
#[must_use]
pub fn magnify(distance: f32, tile: f32, max_scale: f32) -> f32 {
    let influence = 2.0 * tile;
    if !distance.is_finite() || !influence.is_finite() || influence <= 0.0 {
        return 1.0;
    }
    if distance.abs() > influence {
        return 1.0;
    }
    let max_scale = if max_scale.is_finite() {
        max_scale.max(1.0)
    } else {
        1.0
    };
    let t = (distance / influence).clamp(-1.0, 1.0);
    1.0 + (max_scale - 1.0) * 0.5 * (1.0 + (std::f32::consts::PI * t).cos())
}

/// The measured dock anatomy.
///
/// The values are DIPs normalised from the 2x reference. The floor is a
/// rounded rect, not a capsule; the artwork is 80.5% of the tile with continuous
/// corners; the magnification is a shared-edge warped ruler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockMetrics {
    /// Resting tile edge.
    pub tile: f32,
    /// Program artwork edge.
    pub artwork: f32,
    /// Artwork corner radius (continuous).
    pub artwork_radius: f32,
    /// Gap between two resting tiles.
    pub gap: f32,
    /// Floor bottom to artwork bottom.
    pub pad: f32,
    /// Leading/trailing floor pad.
    pub side_pad: f32,
    /// Floor height.
    pub floor_height: f32,
    /// Floor corner radius.
    pub floor_radius: f32,
    /// Separator line thickness.
    pub separator_width: f32,
    /// Separator line height.
    pub separator_height: f32,
    /// Extra horizontal room the separator owns.
    pub separator_extra: f32,
    /// Running-dot width.
    pub dot_width: f32,
    /// Running-dot height.
    pub dot_height: f32,
    /// Artwork bottom to dot centre.
    pub dot_offset: f32,
    /// Peak artwork edge (`largesize`).
    pub peak: f32,
    /// Warped-ruler half width `W`.
    pub influence: f32,
}

impl DockMetrics {
    /// The width one resting tile and its following gap occupy.
    #[must_use]
    pub fn pitch(self) -> f32 {
        non_negative(self.tile) + non_negative(self.gap)
    }

    /// The full rest width of the separator slot: its line plus the extra room.
    #[must_use]
    pub fn separator_slot(self) -> f32 {
        non_negative(self.separator_width) + non_negative(self.separator_extra)
    }

    /// The artwork's bottom inset inside the resting tile.
    ///
    /// The resting tile is centred in the floor, and the artwork is centred in
    /// the tile, so `pad` is the bottom inset used by every magnified icon.
    #[must_use]
    pub fn artwork_bottom_inset(self) -> f32 {
        let floor = non_negative(self.floor_height);
        let tile = non_negative(self.tile).min(floor);
        (floor - tile) / 2.0 + (tile - non_negative(self.artwork).min(tile)) / 2.0
    }
}

/// The Dock warped-ruler edge map.
///
/// `distance` is measured from the pointer in resting space. The reference
/// sinusoid has local scale exactly `peak / tile` at the pointer and exactly
/// `1` at `influence`; beyond the band it continues as a constant outward
/// shift. The map is therefore odd, continuous, monotonic, and far tile widths
/// are exactly the resting pitch. Applying the map to every tile edge makes
/// adjacent tiles share an edge, so no gap can open as the pointer moves.
#[must_use]
pub fn dock_warp(distance: f32, metrics: &DockMetrics) -> f32 {
    let tile = non_negative(metrics.tile);
    let influence = non_negative(metrics.influence);
    let peak = non_negative(metrics.peak);
    if !distance.is_finite() || tile <= 0.0 || influence <= 0.0 || peak <= tile {
        return if distance.is_finite() { distance } else { 0.0 };
    }
    let shift = dock_overflow_margin(metrics);
    if distance.abs() >= influence {
        return distance + shift.copysign(distance);
    }
    distance + shift * (std::f32::consts::PI * distance / (2.0 * influence)).sin()
}

/// The far-field outward shift the magnified dock opens on each side.
///
/// This is the largest amount a painted edge can travel beyond its resting
/// footprint, so the live hit strip is widened by it on both sides while its
/// vertical band stays the dock's strip.
#[must_use]
pub fn dock_overflow_margin(metrics: &DockMetrics) -> f32 {
    let tile = non_negative(metrics.tile);
    let peak = non_negative(metrics.peak);
    let influence = non_negative(metrics.influence);
    if tile <= 0.0 || peak <= tile || influence <= 0.0 {
        return 0.0;
    }
    (peak - tile) / tile * (2.0 * influence / std::f32::consts::PI)
}

/// The warped width of a rest-space span `left..right` around the pointer.
#[must_use]
pub fn dock_span(left: f32, right: f32, metrics: &DockMetrics) -> f32 {
    let warp_left = dock_warp(left, metrics);
    let warp_right = dock_warp(right, metrics);
    (warp_right - warp_left).max(0.0)
}

/// The warped width of one tile at rest-space `left`, relative to the pointer.
#[must_use]
pub fn dock_tile_width(metrics: &DockMetrics, left: f32, pointer: f32) -> f32 {
    let tile = non_negative(metrics.tile);
    dock_span(left - pointer, left + tile - pointer, metrics)
}

/// A tile edge in pointer-local display space.
#[must_use]
pub fn dock_edge(metrics: &DockMetrics, rest: f32, pointer: f32) -> f32 {
    pointer + dock_warp(rest - pointer, metrics)
}

/// One painted slot in the dock strip: an app target or a separator.
///
/// The view records the same cumulative warped edges it lays the row out with,
/// so a press or hover always resolves to the icon actually painted there.
/// `app` is `None` for the separator or empty space, and the hit walk skips it.
#[derive(Clone, Debug, PartialEq)]
pub struct DockSlot<T> {
    /// The app this slot activates, or `None` for a separator or empty slot.
    pub app: Option<T>,
    /// Painted left edge in strip-content points.
    pub left: f32,
    /// Painted right edge in strip-content points.
    pub right: f32,
}

/// The painted centre of a rest-space dock slot centred on `pointer`, in the
/// dock's content space (before the leading side pad).
#[must_use]
pub fn dock_painted_center(metrics: &DockMetrics, left: f32, width: f32, pointer: f32) -> f32 {
    let painted_left = dock_edge(metrics, left, pointer);
    let painted_right = dock_edge(metrics, left + width, pointer);
    (painted_left + painted_right) * 0.5
}

/// The app inside a painted slot that contains `x`.
///
/// `slots` are the exact cumulative spans the view laid out; separator or
/// empty slots (`app == None`) are skipped, so a gap or divider activates
/// nothing. `metrics` is accepted with the strip terms the view already has and
/// keeps this one entry point for both hover and press.
#[must_use]
pub fn dock_hit_test<T: Clone>(x: f32, _metrics: &DockMetrics, slots: &[DockSlot<T>]) -> Option<T> {
    slots.iter().find_map(|slot| {
        let app = slot.app.as_ref()?;
        (x >= slot.left && x < slot.right).then(|| app.clone())
    })
}

/// The measured widths and heights of the three floating islands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IslandMetrics {
    /// Left island width.
    pub left_width: f32,
    /// Middle island width before the display clamp.
    pub middle_width: f32,
    /// Right island width.
    pub right_width: f32,
    /// Left and right island height.
    pub side_height: f32,
    /// Middle island height.
    pub middle_height: f32,
    /// Gap between the physical bottom edge and every island.
    pub margin: f32,
    /// Gap between two islands when they would otherwise meet.
    pub gap: f32,
}

/// The three island rectangles on one display.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IslandFrame {
    /// The left Start/search island.
    pub left: Rect,
    /// The centred app island.
    pub middle: Rect,
    /// The right tray/clock island.
    pub right: Rect,
}

/// Lay out the three islands on one display.
///
/// The side islands pin to the leading and trailing edges; the middle island is
/// centred on the display and then clamped between them with `gap` clearance.
/// Every rectangle stays inside the display, and a display too narrow for all
/// three shrinks the middle to zero rather than overlapping a side island.
#[must_use]
pub fn island_layout(display: Rect, metrics: IslandMetrics) -> IslandFrame {
    if !display.is_finite() || display.width <= 0.0 {
        return IslandFrame::default();
    }
    let margin = non_negative(metrics.margin);
    let gap = non_negative(metrics.gap);
    let side_height = non_negative(metrics.side_height);
    let middle_height = non_negative(metrics.middle_height);
    let left_width = non_negative(metrics.left_width).min(display.width);
    let right_width = non_negative(metrics.right_width).min(display.width);
    let left = Rect::new(
        display.x + margin,
        (display.bottom() - margin - side_height).max(display.y),
        left_width,
        side_height,
    );
    let right = Rect::new(
        (display.right() - margin - right_width).max(display.x),
        (display.bottom() - margin - side_height).max(display.y),
        right_width,
        side_height,
    );
    let inner_left = left.right() + gap;
    // A hidden tray island (zero width) leaves no phantom gap on the right.
    let inner_right = if right_width > 0.0 {
        (right.x - gap).max(inner_left)
    } else {
        (display.right() - margin).max(inner_left)
    };
    let available = (inner_right - inner_left).max(0.0);
    let middle_width = non_negative(metrics.middle_width)
        .min(available)
        .min(display.width);
    let middle_x = (display.center_x() - middle_width / 2.0)
        .clamp(inner_left, (inner_right - middle_width).max(inner_left));
    let middle = Rect::new(
        middle_x,
        (display.bottom() - margin - middle_height).max(display.y),
        middle_width,
        middle_height,
    );
    IslandFrame {
        left,
        middle,
        right,
    }
}

/// The peak tile width: the warped span of one tile centred on the pointer.
#[must_use]
pub fn dock_peak_width(metrics: &DockMetrics) -> f32 {
    let half = non_negative(metrics.tile) / 2.0;
    dock_span(-half, half, metrics)
}

/// The vertical lift of a launch bounce at normalised `phase` (`0..=1`).
#[must_use]
pub fn dock_bounce_offset(phase: f32, height: f32) -> f32 {
    if !phase.is_finite() || !height.is_finite() || phase <= 0.0 || phase >= 1.0 {
        return 0.0;
    }
    (std::f32::consts::PI * phase).sin() * non_negative(height)
}

/// Clamp a rectangle to finite, non-negative values.
fn sanitize(rect: Rect) -> Rect {
    Rect {
        x: if rect.x.is_finite() { rect.x } else { 0.0 },
        y: if rect.y.is_finite() { rect.y } else { 0.0 },
        width: non_negative(rect.width),
        height: non_negative(rect.height),
    }
}

/// Clamp a metric to finite, non-negative values.
fn non_negative(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// Sanitize every metric once so the layout arithmetic never sees NaN.
fn sanitized_metrics(mut metrics: BarMetrics) -> BarMetrics {
    metrics.band = non_negative(metrics.band);
    metrics.tile.width = non_negative(metrics.tile.width);
    metrics.tile.height = non_negative(metrics.tile.height);
    metrics.icon = non_negative(metrics.icon);
    metrics.radius = non_negative(metrics.radius);
    metrics.gutter = non_negative(metrics.gutter);
    metrics.bottom_margin = non_negative(metrics.bottom_margin);
    metrics.control_widths.start = non_negative(metrics.control_widths.start);
    metrics.control_widths.search = non_negative(metrics.control_widths.search);
    metrics.control_widths.gap = non_negative(metrics.control_widths.gap);
    metrics.tray_width = non_negative(metrics.tray_width);
    metrics.app_gap = non_negative(metrics.app_gap);
    metrics
}
