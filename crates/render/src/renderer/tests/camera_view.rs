//! The camera's view (AXP1-E): a rolled up direction turns the picture,
//! and an off-centre projection (a headset eye's) frames it by its edges'
//! angles, matching the desktop's centred one when those are equal.

use super::*;
use crate::renderer::lighting::{camera_matrices, view_matrices};
use crate::{Projection, View};

const FOV: f32 = 70.0;
const ASPECT: f32 = 16.0 / 9.0;

fn camera() -> Camera {
    Camera {
        position: Vec3::new(1.0, 2.0, 3.0),
        look_at: Vec3::new(-4.0, 1.0, -6.0),
        fov_y_degrees: FOV,
    }
}

/// The angles of a centred picture `FOV` high and `ASPECT` wide.
fn centred_angles() -> Projection {
    let vertical = (FOV.to_radians() * 0.5).tan();
    let horizontal = vertical * ASPECT;
    Projection::Angles {
        left: -horizontal.atan(),
        right: horizontal.atan(),
        up: vertical.atan(),
        down: -vertical.atan(),
    }
}

fn assert_close(a: Mat4, b: Mat4) {
    for (x, y) in a.to_cols_array().iter().zip(b.to_cols_array()) {
        assert!((x - y).abs() <= 1e-5 * y.abs().max(1.0), "{a} != {b}");
    }
}

#[test]
fn equal_angles_project_as_the_centred_picture() {
    let view = View {
        up: None,
        projection: centred_angles(),
    };
    let (look, projection) = view_matrices(&camera(), &view, ASPECT);
    let (desktop_look, desktop_projection) = camera_matrices(&camera(), ASPECT);
    assert_eq!(look, desktop_look);
    assert_close(projection, desktop_projection);
    // And the sizes worked out from the picture are the same.
    let (vertical, aspect) = view.half_extent(FOV, ASPECT);
    assert!((vertical - (FOV.to_radians() * 0.5).tan()).abs() < 1e-6);
    assert!((aspect - ASPECT).abs() < 1e-5);
    assert!((view.fov_y_degrees(FOV) - FOV).abs() < 1e-4);
}

#[test]
fn off_centre_angles_put_each_edge_at_its_angle() {
    let (left, right, up, down) = (-0.9_f32, 0.6_f32, 0.7_f32, -0.8_f32);
    let view = View {
        up: None,
        projection: Projection::Angles {
            left,
            right,
            up,
            down,
        },
    };
    let camera = Camera {
        position: Vec3::ZERO,
        look_at: Vec3::NEG_Z,
        fov_y_degrees: FOV,
    };
    let (look, projection) = view_matrices(&camera, &view, ASPECT);
    let screen = |direction: Vec3| {
        let clip = projection * look * (direction * 10.0).extend(1.0);
        clip.truncate().truncate() / clip.w
    };
    // A direction along each edge lands on that edge of the picture.
    let ahead = |x: f32, y: f32| Vec3::new(x.tan(), y.tan(), -1.0);
    assert!((screen(ahead(left, 0.0)).x + 1.0).abs() < 1e-5);
    assert!((screen(ahead(right, 0.0)).x - 1.0).abs() < 1e-5);
    assert!((screen(ahead(0.0, up)).y - 1.0).abs() < 1e-5);
    assert!((screen(ahead(0.0, down)).y + 1.0).abs() < 1e-5);
    // The centred picture holding it reaches its farther edges.
    let (vertical, aspect) = view.half_extent(FOV, ASPECT);
    assert!((vertical - 0.8_f32.tan()).abs() < 1e-6);
    assert!((aspect * vertical - 0.9_f32.tan()).abs() < 1e-5);
}

#[test]
fn an_up_direction_along_the_line_of_sight_keeps_the_world_up() {
    let forward = Vec3::NEG_Z;
    for up in [None, Some(Vec3::Z), Some(Vec3::ZERO), Some(Vec3::NAN)] {
        let view = View {
            up,
            ..View::default()
        };
        assert_eq!(view.up_for(forward), Vec3::Y, "{up:?}");
    }
    let rolled = View {
        up: Some(Vec3::X),
        ..View::default()
    };
    assert_eq!(rolled.up_for(forward), Vec3::X);
}

/// A lit 1-stud block 3 studs above the line of sight, 8 ahead.
fn block_above() -> DrawItem {
    let mut block = big_block_at(Vec3::new(0.0, 3.0, -8.0));
    block.transform = Mat4::from_translation(Vec3::new(0.0, 3.0, -8.0));
    block.material.base_color = [1.0; 3];
    block
}

fn lit(pixels: &[u8], x: usize, y: usize) -> bool {
    pixels[(y * 64 + x) * 4] > 100
}

#[test]
fn a_rolled_up_direction_turns_the_picture() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = list_of(vec![block_above()]);
    list.sun.intensity = 0.0;
    list.ambient.intensity = 1.0;
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.render(&list).unwrap();
    let upright = renderer.read_pixels();
    // The block is above the middle, not beside it.
    assert!(lit(&upright, 32, 15) && !lit(&upright, 15, 32) && !lit(&upright, 48, 32));

    // Up is +X: the head tilted right, so the world's up is to the left.
    list.view.up = Some(Vec3::X);
    renderer.render(&list).unwrap();
    let rolled = renderer.read_pixels();
    assert!(lit(&rolled, 15, 32) && !lit(&rolled, 32, 15) && !lit(&rolled, 48, 32));
}

#[test]
fn equal_angles_draw_the_same_picture_as_the_centred_projection() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = list_of(vec![block_above(), big_block()]);
    list.camera.fov_y_degrees = FOV;
    list.ambient.intensity = 0.5;
    // A square target: the angles are worked out for its aspect.
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.render(&list).unwrap();
    let centred = renderer.read_pixels();
    let vertical = (FOV.to_radians() * 0.5).tan().atan();
    list.view.projection = Projection::Angles {
        left: -vertical,
        right: vertical,
        up: vertical,
        down: -vertical,
    };
    renderer.render(&list).unwrap();
    let angled = renderer.read_pixels();
    let differ = centred
        .chunks(4)
        .zip(angled.chunks(4))
        .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 1))
        .count();
    assert_eq!(differ, 0, "{differ} pixels differ");
}
