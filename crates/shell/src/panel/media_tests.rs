//! Pure helper tests for the media progress and scrub maths.

use super::media::{filled_segments, fraction_to_basis_points, scrub_fraction};

#[test]
fn scrub_fraction_clamps_to_the_track() {
    assert_eq!(scrub_fraction(0.0, 360.0), 0.0);
    assert_eq!(scrub_fraction(360.0, 360.0), 1.0);
    assert_eq!(scrub_fraction(180.0, 360.0), 0.5);
    assert_eq!(scrub_fraction(-10.0, 360.0), 0.0, "left clamps");
    assert_eq!(scrub_fraction(400.0, 360.0), 1.0, "right clamps");
    assert_eq!(scrub_fraction(10.0, 0.0), 0.0, "a zero width is inert");
    assert_eq!(
        scrub_fraction(f32::NAN, 360.0),
        0.0,
        "NaN reads as the start"
    );
    assert_eq!(
        scrub_fraction(100.0, f32::INFINITY),
        0.0,
        "a bad width is inert"
    );
}

#[test]
fn segmented_progress_advances_one_block_per_sixth() {
    assert_eq!(filled_segments(0.0, 6), 0, "empty");
    assert_eq!(filled_segments(1.0 / 6.0, 6), 1, "one block");
    assert_eq!(filled_segments(0.5, 6), 3, "half is three blocks");
    assert_eq!(filled_segments(0.99, 6), 6, "the last block fills");
    assert_eq!(filled_segments(1.0, 6), 6, "full");
    assert_eq!(filled_segments(2.0, 6), 6, "over 100% clamps");
    assert_eq!(filled_segments(-1.0, 6), 0, "under 0% clamps");
    assert_eq!(filled_segments(f32::NAN, 6), 0, "NaN is empty");
    assert_eq!(filled_segments(0.5, 0), 0, "a zero-block bar is empty");
}

#[test]
fn basis_points_round_a_clamped_fraction() {
    assert_eq!(fraction_to_basis_points(0.0), 0);
    assert_eq!(fraction_to_basis_points(0.65), 6_500);
    assert_eq!(fraction_to_basis_points(1.0), 10_000);
    assert_eq!(fraction_to_basis_points(2.0), 10_000, "over 100% clamps");
    assert_eq!(fraction_to_basis_points(-1.0), 0, "under 0% clamps");
    assert_eq!(fraction_to_basis_points(f32::NAN), 0, "NaN is the start");
}
