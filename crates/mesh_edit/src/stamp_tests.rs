//! Stamps: the built-in shapes, image stamps, the zero level and how a
//! stamp turns on the view and lies on a surface.

use std::f32::consts::PI;

use axcenity_assets::Image;
use glam::{Vec2, Vec3};

use crate::stamp::{Stamp, StampKind, StampSettings, StampTurn};

/// A stamp white in its top half and black in its bottom half.
pub(crate) fn top_half() -> Stamp {
    let n = 16;
    let values = (0..n * n)
        .map(|k| if k / n < n / 2 { 1.0 } else { 0.0 })
        .collect();
    Stamp::new("top half", n, values)
}

fn with(stamp: Stamp) -> StampSettings {
    StampSettings {
        stamp: Some(stamp),
        ..StampSettings::default()
    }
}

#[test]
fn every_built_in_stamp_has_a_shape_and_comes_out_the_same_each_time() {
    for kind in StampKind::ALL {
        let stamp = Stamp::built_in(kind);
        let again = Stamp::built_in(kind);
        assert_eq!(stamp, again, "{kind:?} isn't the same twice");
        let samples: Vec<f32> = (0..400)
            .map(|k| {
                let (x, y) = ((k % 20) as f32 / 10.0 - 0.95, (k / 20) as f32 / 10.0 - 0.95);
                stamp.sample(x, y)
            })
            .collect();
        let (low, high) = samples
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(low >= 0.0 && high <= 1.0, "{kind:?} leaves 0 to 1");
        assert!(
            high - low > 0.3,
            "{kind:?} is nearly flat ({low} to {high})"
        );
    }
}

#[test]
fn a_stamp_is_nothing_outside_its_square() {
    let stamp = Stamp::built_in(StampKind::Square);
    assert!(stamp.sample(0.0, 0.0) > 0.99);
    assert_eq!(stamp.sample(1.2, 0.0), 0.0);
    assert_eq!(stamp.sample(0.0, -1.01), 0.0);
    assert_eq!(stamp.sample(f32::NAN, 0.0), 0.0);
}

#[test]
fn an_image_stamp_is_its_brightness_times_its_alpha_set_in_a_square() {
    // 8 wide, 4 high: white and opaque on the left, white but clear on
    // the right.
    let (w, h) = (8u32, 4u32);
    let mut rgba = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[255, 255, 255, if x < 4 { 255 } else { 0 }]);
        }
    }
    let stamp = Stamp::from_image("wide.png", &Image::new(w, h, rgba));
    assert_eq!(stamp.size(), 8);
    // Left half, in the middle band: white.
    assert!(stamp.sample(-0.5, 0.0) > 0.95);
    // Right half: clear, so nothing.
    assert!(stamp.sample(0.5, 0.0) < 0.05);
    // Above and below the wide image: the square's empty bands.
    assert!(stamp.sample(-0.5, 0.8) < 0.05);
    assert!(stamp.sample(-0.5, -0.8) < 0.05);
}

#[test]
fn below_the_zero_level_a_stamp_goes_the_other_way() {
    let mut settings = with(top_half());
    assert!((settings.shape(0.0, 0.5) - 1.0).abs() < 1e-5);
    assert!(settings.shape(0.0, -0.5).abs() < 1e-5);
    settings.zero = 0.5;
    assert!((settings.shape(0.0, 0.5) - 1.0).abs() < 1e-5);
    assert!((settings.shape(0.0, -0.5) + 1.0).abs() < 1e-5);
    // No stamp: the whole brush everywhere.
    assert_eq!(StampSettings::default().shape(0.3, -0.7), 1.0);
}

#[test]
fn a_stamp_turns_on_the_view() {
    let settings = with(top_half());
    let center = Vec2::new(100.0, 100.0);
    // Upright: the white half is above the middle (the view's y runs
    // down).
    let above = Vec2::new(100.0, 80.0);
    let below = Vec2::new(100.0, 120.0);
    assert!(settings.on_view(above, center, 40.0, 0.0) > 0.99);
    assert!(settings.on_view(below, center, 40.0, 0.0) < 0.01);
    // Half a turn puts the white half below.
    assert!(settings.on_view(below, center, 40.0, PI) > 0.99);
    // A quarter turn anticlockwise puts its top on the left.
    let left = Vec2::new(80.0, 100.0);
    assert!(settings.on_view(left, center, 40.0, PI / 2.0) > 0.99);
}

#[test]
fn the_turn_follows_the_stroke_or_spins_at_random() {
    let mut settings = with(top_half());
    assert_eq!(settings.turn_for(1.0, 2.0), 0.0);
    settings.angle = 90.0;
    assert!((settings.turn_for(1.0, 2.0) - PI / 2.0).abs() < 1e-5);
    settings.angle = 0.0;
    settings.turn = StampTurn::Follow;
    // Going up the view (heading a quarter turn) leaves it upright.
    assert!(settings.turn_for(PI / 2.0, 2.0).abs() < 1e-5);
    settings.turn = StampTurn::Random;
    assert_eq!(settings.turn_for(1.0, 2.0), 2.0);
}

#[test]
fn on_a_surface_the_stamps_top_points_up_its_way_and_right_is_to_the_viewers_right() {
    // A wall facing the viewer (+Z), its stamp's top up +Y.
    let settings = with(top_half());
    let (normal, up) = (Vec3::Z, Vec3::Y);
    assert!(settings.on_surface(Vec3::new(0.0, 0.5, 0.0), normal, up, 1.0) > 0.99);
    assert!(settings.on_surface(Vec3::new(0.0, -0.5, 0.0), normal, up, 1.0) < 0.01);
    // Out past the radius: nothing.
    assert_eq!(
        settings.on_surface(Vec3::new(0.0, 1.5, 0.0), normal, up, 1.0),
        0.0
    );
    // A left-half stamp: white where x < 0 is on the viewer's left.
    let n = 16;
    let left = Stamp::new(
        "left",
        n,
        (0..n * n)
            .map(|k| if k % n < n / 2 { 1.0 } else { 0.0 })
            .collect(),
    );
    let settings = with(left);
    assert!(settings.on_surface(Vec3::new(-0.5, 0.0, 0.0), normal, up, 1.0) > 0.99);
    assert!(settings.on_surface(Vec3::new(0.5, 0.0, 0.0), normal, up, 1.0) < 0.01);
    // An `up` that isn't along the surface is laid flat onto it first.
    let tilted = Vec3::new(0.0, 1.0, 1.0);
    assert!(settings.on_surface(Vec3::new(-0.5, 0.0, 0.0), normal, tilted, 1.0) > 0.99);
}

#[test]
fn a_thumbnail_is_its_grey_picture() {
    let picture = top_half().thumbnail(8);
    assert_eq!(picture.len(), 64);
    assert_eq!(picture[0], 255);
    assert_eq!(picture[63], 0);
}
