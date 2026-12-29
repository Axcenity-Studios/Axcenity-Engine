use std::path::PathBuf;

use glam::{Quat, Vec2, Vec3};

use crate::detect::{self, ANCHORS};
use crate::geometry::fit_similarity;
use crate::picture::{Picture, Region, level_angle};
use crate::{BLENDSHAPE_NAMES, BLENDSHAPE_POINTS, Tracker, TrackerOptions, blendshape, models};

/// The models folder for tests that run the models, from
/// `AXCENITY_FACE_MODELS`; `None` (the test passes without checking) when
/// it isn't set, since the models are never in the repository.
fn models_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("AXCENITY_FACE_MODELS")?);
    models::installed(&dir).then_some(dir)
}

#[test]
fn the_face_finder_has_896_anchors_in_two_grids() {
    let anchors = detect::anchors();
    assert_eq!(anchors.len(), ANCHORS);
    // First grid: 16 × 16 cells, two anchors each.
    assert_eq!(anchors[0], Vec2::splat(0.5 / 16.0));
    assert_eq!(anchors[1], anchors[0]);
    assert_eq!(anchors[2], Vec2::new(1.5 / 16.0, 0.5 / 16.0));
    // Second grid: 8 × 8 cells, six anchors each.
    assert_eq!(anchors[512], Vec2::splat(0.5 / 8.0));
    assert_eq!(anchors[517], anchors[512]);
    assert_eq!(anchors[518], Vec2::new(1.5 / 8.0, 0.5 / 8.0));
    assert_eq!(anchors[895], Vec2::splat(7.5 / 8.0));
}

#[test]
fn a_level_line_needs_no_turn_and_a_tilted_one_turns_clockwise() {
    assert_eq!(level_angle(Vec2::ZERO, Vec2::X), 0.0);
    // The far eye lower on screen (y runs down): a clockwise turn.
    let a = level_angle(Vec2::ZERO, Vec2::new(1.0, 1.0));
    assert!((a - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    let region = Region {
        center: Vec2::new(100.0, 50.0),
        size: Vec2::splat(20.0),
        rotation: a,
    };
    // The crop's own x axis then runs along that tilted line.
    let along = region.to_picture(Vec2::new(1.0, 0.5)) - region.center;
    assert!((along.normalize() - Vec2::new(1.0, 1.0).normalize()).length() < 1e-5);
}

#[test]
fn a_crop_maps_pixel_corners_as_googles_runner_does() {
    // 4 × 2 picture, each pixel's red = 10 × its column, green = its row.
    let rgb: Vec<u8> = (0..2)
        .flat_map(|row| (0..4).flat_map(move |col| [col * 10, row, 0]))
        .collect();
    let picture = Picture::new(4, 2, &rgb).unwrap();
    let whole = Region::whole(&picture);
    assert_eq!(whole.size, Vec2::splat(4.0));
    let crop = whole.crop(&picture, 4, 0.0, 255.0);
    let at = |row: usize, col: usize| &crop[(row * 4 + col) * 3..(row * 4 + col) * 3 + 3];
    // The square overhangs the picture by a row above and below: the
    // crop's rows 1 and 2 are the picture's rows 0 and 1, pixel for pixel.
    assert_eq!(at(0, 2), &[0.0; 3]);
    assert_eq!(at(1, 2), &[20.0, 0.0, 0.0]);
    assert_eq!(at(2, 3), &[30.0, 1.0, 0.0]);
    assert_eq!(at(3, 0), &[0.0; 3]);
    assert!(Picture::new(4, 3, &rgb).is_none());
}

#[test]
fn the_head_fit_finds_a_known_turn_size_and_place() {
    let points: Vec<Vec3> = (0..40)
        .map(|i| {
            let t = i as f32 * 0.7;
            Vec3::new(t.sin() * 6.0, t.cos() * 8.0, (t * 1.3).sin() * 3.0)
        })
        .collect();
    let rotation = Quat::from_euler(glam::EulerRot::YXZ, 0.4, -0.2, 0.1);
    let (scale, translation) = (13.0, Vec3::new(640.0, -360.0, 20.0));
    let pose = fit_similarity(
        points
            .iter()
            .map(|&p| (p, rotation * (p * scale) + translation, 1.0)),
    )
    .unwrap();
    assert!(pose.rotation.angle_between(rotation) < 1e-4, "{pose:?}");
    assert!((pose.scale - scale).abs() < 1e-3);
    assert!((pose.translation - translation).length() < 1e-2);
    let p = points[7];
    assert!((pose.unplace(pose.place(p)) - p).length() < 1e-4);
}

#[test]
fn only_the_pinned_model_download_is_taken() {
    assert!(models::check(b"not the models").is_err());
    let wrong = vec![0u8; models::BUNDLE_SIZE as usize];
    assert!(models::check(&wrong).is_err());
    let dir = std::env::temp_dir().join(format!("facecap-unpack-{}", std::process::id()));
    assert!(models::unpack(b"not a zip", &dir).is_err());
    assert!(!models::installed(&dir));
}

#[test]
fn the_face_weights_are_apples_shape_names_after_neutral() {
    assert_eq!(BLENDSHAPE_NAMES[0], "_neutral");
    assert_eq!(blendshape("jawOpen"), Some(25));
    assert_eq!(blendshape("eyeBlinkLeft"), Some(9));
    // The weights model reads the irises' ten points last.
    assert_eq!(
        BLENDSHAPE_POINTS[136..],
        [468, 469, 470, 471, 472, 473, 474, 475, 476, 477]
    );
    assert!(BLENDSHAPE_POINTS.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn the_models_load_and_find_no_face_in_a_blank_picture() {
    let Some(dir) = models_dir() else { return };
    let mut tracker = Tracker::open(&dir, TrackerOptions::default()).unwrap();
    assert!(tracker.canonical().points.len() >= 468);
    let grey = vec![128u8; 320 * 240 * 3];
    let picture = Picture::new(320, 240, &grey).unwrap();
    assert!(tracker.track(&picture).unwrap().is_none());
}
