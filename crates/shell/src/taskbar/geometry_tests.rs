//! Property-style tests for the pure bar geometry.

use super::geometry::{
    BarMetrics, ClusterLayout, ControlWidths, DockMetrics, IslandMetrics, LayoutInput,
    MonitorFrame, Rect, Size, bottom_window_rect, capacity, dock_bounce_offset, dock_peak_width,
    dock_span, dock_tile_width, dock_warp, island_layout, island_window_height, layout, magnify,
};

fn metrics() -> BarMetrics {
    BarMetrics {
        band: 48.0,
        tile: Size {
            width: 44.0,
            height: 48.0,
        },
        icon: 24.0,
        radius: 10.0,
        gutter: 6.0,
        bottom_margin: 0.0,
        control_widths: ControlWidths {
            start: 44.0,
            search: 44.0,
            gap: 0.0,
        },
        tray_width: 229.6,
        app_gap: 0.0,
        state: Default::default(),
    }
}

fn monitor(width: f32) -> MonitorFrame {
    MonitorFrame {
        bounds: Rect::new(0.0, 0.0, width, 720.0),
        work_area: Rect::new(0.0, 0.0, width, 720.0),
        scale: 1.0,
        primary: true,
    }
}

fn input(width: f32, roster: usize, layout: ClusterLayout) -> LayoutInput {
    LayoutInput {
        monitor: monitor(width),
        metrics: metrics(),
        layout,
        roster,
        tray: true,
    }
}

#[test]
fn every_rect_is_finite_and_inside_the_display() {
    for width in [320.0, 720.0, 960.0, 1280.0, 1920.0] {
        for roster in [0, 1, 4, 12, 32] {
            for cluster in [ClusterLayout::Centered, ClusterLayout::Split] {
                let frame = layout(&input(width, roster, cluster));
                for rect in [
                    frame.body,
                    frame.controls,
                    frame.cluster,
                    frame.apps,
                    frame.tray,
                    frame.overflow.unwrap_or_default(),
                ] {
                    assert!(rect.is_finite(), "{rect:?} must be finite");
                    assert!(rect.x >= -0.5, "{rect:?} left of the display");
                    assert!(rect.y >= -0.5, "{rect:?} above the display");
                    assert!(
                        rect.right() <= width + 0.5,
                        "{rect:?} right of {width} display"
                    );
                    assert!(rect.bottom() <= 720.5, "{rect:?} below the display");
                }
            }
        }
    }
}

#[test]
fn controls_apps_and_tray_never_overlap() {
    for width in [320.0, 480.0, 720.0, 960.0, 1280.0, 1920.0] {
        // A display narrower than the tray plus the two controls cannot hold
        // every run; only the physically possible widths assert no overlap.
        let possible = width >= 229.6 + 88.0 + 12.0;
        if !possible {
            continue;
        }

        for roster in [0, 1, 2, 6, 12, 40] {
            for cluster in [ClusterLayout::Centered, ClusterLayout::Split] {
                let frame = layout(&input(width, roster, cluster));
                assert!(
                    !frame.apps.overlaps(frame.tray),
                    "{width} {roster} {cluster:?}: apps {:?} hit tray {:?}",
                    frame.apps,
                    frame.tray
                );
                assert!(
                    !frame.controls.overlaps(frame.tray),
                    "{width} {roster} {cluster:?}: controls hit tray"
                );
                if cluster == ClusterLayout::Split {
                    assert!(
                        !frame.controls.overlaps(frame.apps),
                        "{width} {roster}: split controls hit apps"
                    );
                }
            }
        }
    }
}

#[test]
fn the_cluster_is_centred_when_there_is_room() {
    for width in [960.0, 1280.0, 1920.0] {
        for roster in [0, 6] {
            for cluster in [ClusterLayout::Centered, ClusterLayout::Split] {
                let frame = layout(&input(width, roster, cluster));
                let delta = (frame.cluster.center_x() - width / 2.0).abs();
                assert!(
                    delta <= 0.5,
                    "{width} {roster} {cluster:?}: cluster {:?} is {delta} from centre",
                    frame.cluster
                );
            }
        }
    }
}

#[test]
fn capacity_is_monotonic_in_width_and_reduces_before_overlap() {
    let mut previous = 0;
    for width in (320..=1920).step_by(40) {
        let slots = capacity(&input(width as f32, 40, ClusterLayout::Centered));
        assert!(
            slots >= previous,
            "capacity fell from {previous} to {slots} at {width}"
        );
        previous = slots;
    }
    assert!(previous > 0, "a wide display fits at least one slot");

    for width in [360.0, 480.0, 720.0] {
        let request = input(width, 40, ClusterLayout::Centered);
        let frame = layout(&request);
        assert_eq!(
            frame.visible_slots + frame.overflow_slots,
            request.roster,
            "every roster entry is either visible or in the flyout"
        );
        assert!(
            frame.visible_slots <= capacity(&request),
            "the visible slots never exceed the free band"
        );
        assert!(
            !frame.apps.overlaps(frame.tray),
            "capacity must shrink before the app run reaches the tray at {width}: apps {:?} tray {:?}",
            frame.apps,
            frame.tray
        );
    }
}

#[test]
fn one_slot_fits_at_the_smallest_usable_band() {
    let request = input(420.0, 9, ClusterLayout::Split);
    assert!(capacity(&request) >= 1);
    let frame = layout(&request);
    assert_eq!(frame.visible_slots + frame.overflow_slots, 9);
    assert!(frame.visible_slots >= 1);
}

#[test]
fn the_same_dip_layout_holds_at_every_scale() {
    let base = layout(&input(1280.0, 12, ClusterLayout::Centered));
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut request = input(1280.0, 12, ClusterLayout::Centered);
        request.monitor.scale = scale;
        let frame = layout(&request);
        assert_eq!(frame, base, "DIP layout must not depend on scale {scale}");
    }
}

#[test]
fn island_window_height_clamps_between_the_floor_and_the_adaptive_maximum() {
    assert_eq!(
        island_window_height(384.0),
        540.0,
        "short displays keep 540"
    );
    assert_eq!(island_window_height(540.0), 540.0, "the 2x baseline");
    assert_eq!(
        island_window_height(720.0),
        720.0,
        "150% uses its full height"
    );
    assert_eq!(island_window_height(744.0), 744.0, "the adaptive maximum");
    assert_eq!(
        island_window_height(1080.0),
        744.0,
        "tall displays clamp to 744"
    );
    for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            island_window_height(invalid),
            540.0,
            "invalid logical height {invalid} falls back to the 540 default"
        );
    }
}

#[test]
fn the_surface_window_sits_on_the_physical_bottom_of_each_display() {
    let primary = bottom_window_rect((1920, 1080), 1.0, 720.0, 165.0);
    assert_eq!(primary, Rect::new(600.0, 915.0, 720.0, 165.0));

    // A secondary display has its own size and never shares the primary rect.
    let secondary = bottom_window_rect((2560, 1440), 1.0, 720.0, 165.0);
    assert_eq!(
        secondary,
        Rect::new(920.0, 1275.0, 720.0, 165.0),
        "a 720 pt surface centres on the secondary width and ends at its bottom"
    );
    assert_ne!(primary, secondary);

    // The work area is deliberately not an input: a takeover reservation shrinks
    // it, and the bar must still reach the monitor edge.
    assert_eq!(primary.bottom(), 1080.0);
}

#[test]
fn the_surface_window_converts_physical_pixels_at_every_dpi() {
    let cases = [
        ((1920, 1080), 1.0_f32),
        ((1920, 1080), 1.25),
        ((2560, 1440), 1.5),
        ((3840, 2160), 2.0),
    ];
    for (display, scale) in cases {
        let rect = bottom_window_rect(display, scale, 720.0, 165.0);
        let logical_width = display.0 as f32 / scale;
        let logical_height = display.1 as f32 / scale;
        assert!(
            (rect.bottom() - logical_height).abs() <= 0.5,
            "{display:?} @ {scale}: surface {rect:?} misses the display bottom"
        );
        assert!(
            (rect.center_x() - logical_width / 2.0).abs() <= 0.5,
            "{display:?} @ {scale}: surface {rect:?} is not horizontally centred"
        );
        assert!(
            rect.center_y() > logical_height / 2.0,
            "{display:?} @ {scale}: the surface must not be vertically centred"
        );
        let physical_bottom = (rect.y * scale).round() + (rect.height * scale).round();
        assert!(
            (physical_bottom - display.1 as f32).abs() <= 1.0,
            "{display:?} @ {scale}: window bottom {physical_bottom} misses the physical edge"
        );
    }
}

#[test]
fn magnification_is_symmetric_flat_and_bounded() {
    for tile in [40.0, 44.0, 48.0, 52.0] {
        let influence = 2.0 * tile;
        let max = 1.5;
        assert!((magnify(0.0, tile, max) - max).abs() < 1e-6);
        assert!((magnify(influence, tile, max) - 1.0).abs() < 1e-6);
        assert!((magnify(-influence, tile, max) - 1.0).abs() < 1e-6);
        assert_eq!(magnify(influence + 0.01, tile, max), 1.0);
        assert_eq!(magnify(-influence - 0.01, tile, max), 1.0);

        let center = magnify(0.0, tile, max);
        let near = magnify(0.5, tile, max);
        let edge = magnify(influence - 0.5, tile, max);
        assert!(center >= near && near >= edge, "the falloff is monotonic");
        assert!((magnify(10.0, tile, max) - magnify(-10.0, tile, max)).abs() < 1e-6);
        assert!((magnify(20.0, tile, max) - magnify(-20.0, tile, max)).abs() < 1e-6);
    }
}

#[test]
fn invalid_metrics_never_panic_or_produce_nan() {
    let request = LayoutInput {
        monitor: monitor(1280.0),
        metrics: BarMetrics {
            band: f32::NAN,
            tile: Size {
                width: f32::NAN,
                height: -4.0,
            },
            tray_width: f32::INFINITY,
            gutter: -2.0,
            ..metrics()
        },
        layout: ClusterLayout::Centered,
        roster: 7,
        tray: true,
    };
    let frame = layout(&request);
    assert!(frame.body.is_finite());
    assert!(frame.tray.is_finite());
    assert_eq!(frame.visible_slots + frame.overflow_slots, 7);
    assert_eq!(magnify(f32::NAN, 48.0, 1.5), 1.0);
}

fn dock() -> DockMetrics {
    DockMetrics {
        tile: 44.0,
        artwork: 44.0 * 0.805,
        artwork_radius: 44.0 * 0.805 * 0.225,
        gap: 44.0 * 0.096,
        pad: 16.0,
        side_pad: 10.0,
        floor_height: 44.0 * 0.805 + 32.0,
        floor_radius: 18.0,
        separator_width: 1.0,
        separator_height: 36.0,
        separator_extra: 22.0,
        dot_width: 3.0,
        dot_height: 4.0,
        dot_offset: 5.0,
        peak: 44.0 * 1.6,
        influence: 4.0 * 44.0,
    }
}

#[test]
fn dock_warp_keeps_the_resting_pitch_outside_the_influence_band() {
    let metrics = dock();
    let shift = dock_warp(metrics.influence, &metrics) - metrics.influence;
    assert!(shift > 0.0, "the far edges move outward, never inward");
    for distance in [226.5, 500.0, -226.5, -500.0] {
        assert!(
            (dock_warp(distance, &metrics) - (distance + shift.copysign(distance))).abs() < 1e-4,
            "far distance {distance} must keep the resting pitch"
        );
    }
    assert!((dock_span(226.5, 226.5 + metrics.tile, &metrics) - metrics.tile).abs() < 1e-4);
    assert_eq!(dock_warp(0.0, &metrics), 0.0);
}

#[test]
fn dock_warp_has_the_peak_slope_and_stays_symmetric_and_monotonic() {
    let metrics = dock();
    let h = 1e-3;
    let slope = (dock_warp(h, &metrics) - dock_warp(-h, &metrics)) / (2.0 * h);
    assert!(
        (slope - metrics.peak / metrics.tile).abs() < 0.01,
        "local peak scale must be H/h, got {slope}"
    );
    for distance in [0.0, 1.0, 40.0, 100.0, 225.9] {
        assert!(
            (dock_warp(distance, &metrics) + dock_warp(-distance, &metrics)).abs() < 1e-4,
            "warp is odd at {distance}"
        );
    }
    let mut previous = f32::NEG_INFINITY;
    for step in -400..=400 {
        let x = step as f32;
        let value = dock_warp(x, &metrics);
        assert!(
            value >= previous,
            "warp must be monotonic at {x}: {previous} -> {value}"
        );
        previous = value;
    }
}

#[test]
fn dock_peak_is_the_measured_largesize_and_shared_edges_never_gap() {
    let metrics = dock();
    let peak = dock_peak_width(&metrics);
    assert!(
        (peak - metrics.peak).abs() < 0.5,
        "peak tile must be the measured peak, got {peak}"
    );
    assert!(peak <= 96.0, "the dock never presents a 128 pt icon");

    // Every adjacent pair of tiles shares exactly one edge; the sum of their
    // warped widths is the warped span between the first and last edge.
    let pointer = 37.0;
    let mut total = 0.0;
    let mut rest = 0.0;
    for index in 0..8 {
        let width = dock_tile_width(&metrics, rest, pointer);
        assert!(
            width >= metrics.tile - 1e-4,
            "a tile never shrinks, got {width}"
        );
        total += width;
        rest += metrics.tile;
        if index < 7 {
            total += dock_span(rest - pointer, rest + metrics.gap - pointer, &metrics);
            rest += metrics.gap;
        }
    }
    let last_right = 8.0 * (metrics.tile + metrics.gap) - metrics.gap;
    let outer = dock_span(-pointer, last_right - pointer, &metrics);
    assert!(
        (total - outer).abs() < 1e-3,
        "shared edges must tile the whole run: {total} vs {outer}"
    );
}

#[test]
fn dock_artwork_sits_sixteen_points_above_the_floor_bottom() {
    let metrics = dock();
    let inset = metrics.artwork_bottom_inset();
    assert!(
        (inset - 16.0).abs() < 0.01,
        "the artwork bottom pad must be 16 pt, got {inset}"
    );
    assert!(
        (metrics.floor_height - (metrics.artwork + 32.0)).abs() < 0.01,
        "the floor is the artwork plus the top and bottom pad"
    );
}

#[test]
fn dock_bounce_starts_and_ends_on_the_floor() {
    assert_eq!(dock_bounce_offset(0.0, 18.0), 0.0);
    assert_eq!(dock_bounce_offset(1.0, 18.0), 0.0);
    assert_eq!(dock_bounce_offset(0.5, 18.0), 18.0);
    assert!(dock_bounce_offset(0.25, 18.0) > 0.0);
    assert_eq!(dock_bounce_offset(f32::NAN, 18.0), 0.0);
    assert_eq!(dock_bounce_offset(0.5, f32::NAN), 0.0);
}

#[test]
fn invalid_dock_metrics_never_panic_or_produce_nan() {
    let bad = DockMetrics {
        tile: f32::NAN,
        influence: -1.0,
        peak: f32::INFINITY,
        ..dock()
    };
    assert_eq!(dock_warp(12.0, &bad), 12.0);
    assert!(dock_warp(f32::NAN, &bad).is_finite());
    assert!(dock_span(0.0, 10.0, &bad).is_finite());
    assert!(dock_peak_width(&bad).is_finite());
}

#[test]
fn island_layout_material_at_100_125_150_200() {
    use openotch_ui::theme::IslandTokens;
    let island = IslandTokens::material();
    let requested = 16.0 + 9.0 * island.slot + 8.0 * island.app_gap;
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let width = (1920.0 / scale).round();
        let height = (1080.0 / scale).round();
        let display = Rect::new(0.0, 0.0, width, height);
        let metrics = IslandMetrics {
            left_width: island.left_width,
            middle_width: requested,
            right_width: island.right_width,
            side_height: island.plate_height,
            middle_height: island.middle_height,
            margin: island.margin,
            gap: island.space,
        };
        let frame = island_layout(display, metrics);
        for rect in [frame.left, frame.middle, frame.right] {
            assert!(rect.is_finite(), "{scale}x: {rect:?} is finite");
            assert!(
                rect.width > 0.0 && rect.height > 0.0,
                "{scale}x: {rect:?} has a positive size"
            );
            assert!(rect.x >= 0.0 && rect.y >= 0.0, "{scale}x: {rect:?}");
            assert!(
                rect.right() <= width + 0.5,
                "{scale}x: {rect:?} stays on the display"
            );
            assert!(
                rect.bottom() <= height + 0.5,
                "{scale}x: {rect:?} stays above the bottom"
            );
            assert!(
                (rect.height - island.plate_height).abs() <= 0.5,
                "{scale}x: the plates stay 56 high, got {rect:?}"
            );
            assert!(
                (rect.bottom() - (height - island.margin)).abs() <= 0.5,
                "{scale}x: the plates keep the 8 pt margin, got {rect:?}"
            );
        }
        assert!(!frame.left.overlaps(frame.middle), "{scale}x left overlaps");
        assert!(
            !frame.middle.overlaps(frame.right),
            "{scale}x middle overlaps"
        );
        if frame.middle.width >= requested - 0.5 {
            assert!(
                (frame.middle.center_x() - width / 2.0).abs() <= 1.0,
                "{scale}x: the unclamped middle plate is centred, got {:?}",
                frame.middle
            );
        }
    }
}

fn input_with(
    width: f32,
    roster: usize,
    layout: ClusterLayout,
    metrics: BarMetrics,
) -> LayoutInput {
    LayoutInput {
        monitor: monitor(width),
        metrics,
        layout,
        roster,
        tray: true,
    }
}

#[test]
fn control_widths_total_adds_the_gap_only_with_a_visible_search() {
    let field = ControlWidths {
        start: 44.0,
        search: 188.0,
        gap: 8.0,
    };
    assert_eq!(field.total(), 240.0);
    let icon = ControlWidths {
        start: 44.0,
        search: 44.0,
        gap: 8.0,
    };
    assert_eq!(icon.total(), 96.0);
    let hidden = ControlWidths {
        start: 44.0,
        search: 0.0,
        gap: 8.0,
    };
    assert_eq!(
        hidden.total(),
        44.0,
        "a hidden search contributes no width and no gap"
    );
}

#[test]
fn field_icon_and_hidden_widths_change_capacity_and_the_control_run() {
    let mut field = metrics();
    field.control_widths = ControlWidths {
        start: 44.0,
        search: 188.0,
        gap: 8.0,
    };
    let mut icon = field;
    icon.control_widths.search = 44.0;
    let mut hidden = field;
    hidden.control_widths.search = 0.0;

    let field_frame = layout(&input_with(960.0, 8, ClusterLayout::Centered, field));
    let icon_frame = layout(&input_with(960.0, 8, ClusterLayout::Centered, icon));
    let hidden_frame = layout(&input_with(960.0, 8, ClusterLayout::Centered, hidden));

    assert_eq!(field_frame.controls.width, 240.0);
    assert_eq!(icon_frame.controls.width, 96.0);
    assert_eq!(hidden_frame.controls.width, 44.0);
    assert!(
        hidden_frame.controls.width < icon_frame.controls.width
            && icon_frame.controls.width < field_frame.controls.width
    );

    for cluster in [ClusterLayout::Centered, ClusterLayout::Split] {
        let field_cap = capacity(&input_with(960.0, 8, cluster, field));
        let icon_cap = capacity(&input_with(960.0, 8, cluster, icon));
        let hidden_cap = capacity(&input_with(960.0, 8, cluster, hidden));
        assert!(
            hidden_cap >= icon_cap && icon_cap >= field_cap,
            "{cluster:?}: hiding or shrinking search never reduces capacity: {hidden_cap} {icon_cap} {field_cap}"
        );
        assert!(
            hidden_cap > field_cap || cluster == ClusterLayout::Split,
            "{cluster:?}: the field consumes more room than the hidden affordance"
        );
    }
}
