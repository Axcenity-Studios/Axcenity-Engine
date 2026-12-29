//! The light the ground bounces up from the world's own ground
//! (`Sky::world_ground`, `Lighting.GroundFromWorld`) rather than the fixed
//! `Sky::ground_color`: it lights a wall in the shade as bright and as warm
//! as the ground under it makes it, and changes over a couple of seconds,
//! not at once, as the ground under the camera does.

use super::super::scene::ground_ratio;
use super::*;

/// The ground's colour as the bounce takes it: 0.6 of its colour kept.
fn softened(albedo: [f32; 3]) -> Vec3 {
    let albedo = Vec3::from(albedo);
    Vec3::splat(albedo.dot(Vec3::new(0.2126, 0.7152, 0.0722))).lerp(albedo, 0.6)
}

fn sky_with(world_ground: Option<[f32; 3]>) -> Sky {
    Sky {
        world_ground,
        ..Sky::default()
    }
}

#[test]
fn the_worlds_ground_is_taken_at_once_then_eased_toward_and_held_while_time_stands_still() {
    let fixed = super::super::lighting::linear_color(Sky::default().ground_color);
    let mut kept = None;
    // Nothing said: the fixed ground, and nothing kept.
    assert_eq!(ground_ratio(&mut kept, &sky_with(None), 0.0), Vec3::ONE);
    assert!(kept.is_none());
    // The first ground said is taken whole.
    let grass = [0.08, 0.12, 0.04];
    let first = ground_ratio(&mut kept, &sky_with(Some(grass)), 1.0);
    assert!((first * fixed - softened(grass)).abs().max_element() < 1.0e-5);
    // Onto sand: a sixtieth of a second moves less than 1% of the way...
    let sand = [0.35, 0.28, 0.18];
    let step = ground_ratio(&mut kept, &sky_with(Some(sand)), 1.0 + 1.0 / 60.0);
    let moved = (step - first) / (softened(sand) / fixed - first);
    assert!(
        moved.max_element() < 0.01 && moved.min_element() > 0.0,
        "{moved}"
    );
    // ...still time moves nothing...
    let held = ground_ratio(&mut kept, &sky_with(Some(sand)), 1.0 + 1.0 / 60.0);
    assert_eq!(held, step);
    // ...and about 6 seconds on it is all but there.
    let mut ratio = held;
    for frame in 2..=360 {
        ratio = ground_ratio(&mut kept, &sky_with(Some(sand)), 1.0 + frame as f32 / 60.0);
    }
    assert!(
        (ratio * fixed - softened(sand)).abs().max_element() < 0.02,
        "{ratio}"
    );
    // A long pause (a hitch, a paused game) moves it no more than a second.
    let mut kept = Some((first, 0.0));
    let jumped = ground_ratio(&mut kept, &sky_with(Some(sand)), 100.0);
    let moved = (jumped - first) / (softened(sand) / fixed - first);
    assert!(moved.max_element() < 0.5, "{moved}");
    // When the host stops saying, it eases back to the fixed ground and
    // forgets.
    let mut kept = Some((first, 0.0));
    for frame in 1..=1200 {
        ground_ratio(&mut kept, &sky_with(None), frame as f32 / 60.0);
    }
    assert!(kept.is_none());
}

/// The middle of a 160 × 90 frame of a wall facing away from the sun, its
/// face in the shade filling the frame: the mean of each channel.
fn shaded_wall(device: &wgpu::Device, queue: &wgpu::Queue, sky: Sky) -> [f32; 3] {
    let mut wall = item(Shape::Block, Vec3::new(0.0, 2.0, 0.0), 1.0);
    wall.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(1.0, 8.0, 20.0),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, 2.0, 0.0),
    );
    // A light grey render, about a concrete wall's.
    wall.material.base_color = [0.7, 0.7, 0.7];
    wall.material.roughness = 0.9;
    let mut list = list_of(vec![wall]);
    list.camera = Camera {
        position: Vec3::new(-6.0, 2.0, 0.0),
        look_at: Vec3::new(0.0, 2.0, 0.0),
        fov_y_degrees: 60.0,
    };
    list.sky = sky;
    list.sun = Sun {
        direction: Vec3::new(1.0, 0.9, 0.3).normalize(),
        color: [1.0, 0.97, 0.92],
        intensity: 3.0,
    };
    list.ambient = AmbientLight {
        intensity: 0.0,
        ..list.ambient
    };
    list.post = PostProcessing::default();
    let (width, height) = (160, 90);
    let mut renderer = TextureRenderer::new(device, queue, width, height);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let mut sum = [0.0f32; 3];
    let mut count = 0.0;
    for y in 30..60 {
        for x in 50..110 {
            let at = ((y * width + x) * 4) as usize;
            for (total, &value) in sum.iter_mut().zip(&pixels[at..at + 3]) {
                *total += f32::from(value);
            }
            count += 1.0;
        }
    }
    sum.map(|total| total / count)
}

/// The road thread's noise wall (2026-12-29): in the shade over light
/// ground a grey wall drew blue-black, lit by the sky and the fixed dark
/// grey ground. Over sand it is brighter and warmer; over ground as dark
/// as the fixed one, the same as before.
#[test]
fn a_shaded_wall_is_lit_by_the_ground_under_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let before = shaded_wall(&device, &queue, sky_with(None));
    let fixed = super::super::lighting::linear_color(Sky::default().ground_color);
    let same = shaded_wall(&device, &queue, sky_with(Some(fixed.to_array())));
    let sand = shaded_wall(&device, &queue, sky_with(Some([0.4, 0.32, 0.2])));
    eprintln!("before {before:?}, fixed ground said {same:?}, sand {sand:?}");
    assert!(before[1] > 10.0, "the wall is lit by the sky: {before:?}");
    for c in 0..3 {
        assert!(
            (same[c] - before[c]).abs() < 1.0,
            "the fixed ground said changes nothing: {before:?} vs {same:?}"
        );
    }
    assert!(
        sand[1] > before[1] * 1.1,
        "sand lights the shade more: {before:?} vs {sand:?}"
    );
    let warmth = |c: [f32; 3]| c[0] / c[2].max(1.0);
    assert!(
        warmth(sand) > warmth(before) + 0.02,
        "and warmer: {before:?} vs {sand:?}"
    );
}
