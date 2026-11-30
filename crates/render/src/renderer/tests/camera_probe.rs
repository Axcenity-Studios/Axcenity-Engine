//! The camera's reflection probe (renderer/camera_probe.rs, RP5): a mirror
//! shows what stands behind the camera, the right way round, a smooth floor
//! under a roof reflects the roof and not the bright sky, and turning it off
//! frees it and draws as before.

use super::*;

/// The frame size, square.
const SIZE: u32 = 64;

/// Screen-space reflections off, so only the probes and the sky reflect.
fn camera_probe(on: bool) -> crate::GraphicsSettings {
    crate::GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Off),
        screen_space_reflections: Some(false),
        camera_reflection_probe: Some(on),
        ..crate::GraphicsSettings::default()
    }
}

fn block(size: Vec3, position: Vec3, material: Material) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }
}

fn glowing(color: [f32; 3]) -> Material {
    Material {
        base_color: [0.0; 3],
        emissive: color,
        ..Material::default()
    }
}

fn mirror() -> Material {
    Material {
        base_color: [0.95; 3],
        metalness: 1.0,
        roughness: 0.02,
        ..Material::default()
    }
}

/// A mirror ahead of the camera, facing it, and behind the camera a
/// glowing red wall on its left and a blue one on its right.
fn mirror_and_walls() -> DrawList {
    let mut list = list_of(vec![
        block(
            Vec3::new(60.0, 60.0, 1.0),
            Vec3::new(0.0, 0.0, -6.5),
            mirror(),
        ),
        block(
            Vec3::new(40.0, 40.0, 2.0),
            Vec3::new(-20.0, 0.0, 20.0),
            glowing([1.0, 0.0, 0.0]),
        ),
        block(
            Vec3::new(40.0, 40.0, 2.0),
            Vec3::new(20.0, 0.0, 20.0),
            glowing([0.0, 0.0, 1.0]),
        ),
    ]);
    list.camera = Camera {
        position: Vec3::new(0.0, 0.0, 6.0),
        look_at: Vec3::new(0.0, 0.0, -6.0),
        fov_y_degrees: 60.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.0;
    list.shadows.enabled = false;
    list
}

fn pixel(pixels: &[u8], (x, y): (u32, u32)) -> [u8; 4] {
    pixels[((y * SIZE + x) * 4) as usize..][..4]
        .try_into()
        .unwrap()
}

/// Draws `list` `frames` times and reads the last.
fn frames(renderer: &mut TextureRenderer, list: &DrawList, frames: usize) -> Vec<u8> {
    for _ in 0..frames {
        renderer.render(list).unwrap();
    }
    renderer.read_pixels()
}

#[test]
fn a_mirror_shows_what_stands_behind_the_camera_the_right_way_round() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = mirror_and_walls();
    let (left, right) = ((SIZE / 4, SIZE / 2), (SIZE * 3 / 4, SIZE / 2));
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&camera_probe(false));
    let off = frames(&mut renderer, &list, 1);
    let red_minus_blue = |p: [u8; 4]| i32::from(p[0]) - i32::from(p[2]);
    for at in [left, right] {
        assert!(
            red_minus_blue(pixel(&off, at)).abs() < 30,
            "without it the mirror shows the sky: {:?}",
            pixel(&off, at)
        );
    }
    renderer.set_graphics(&camera_probe(true));
    // The first frame draws the whole cube and reflects it.
    let on = frames(&mut renderer, &list, 1);
    let (seen_left, seen_right) = (pixel(&on, left), pixel(&on, right));
    assert!(
        red_minus_blue(seen_left) > 60,
        "the red wall behind on the left: {seen_left:?}"
    );
    assert!(
        red_minus_blue(seen_right) < -60,
        "the blue wall behind on the right: {seen_right:?}"
    );
    // Then one face a frame, which keeps it.
    let later = frames(&mut renderer, &list, 6);
    assert!(red_minus_blue(pixel(&later, left)) > 60);
    assert!(red_minus_blue(pixel(&later, right)) < -60);
}

#[test]
fn a_smooth_floor_under_a_roof_reflects_the_roof_not_the_sky() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let floor = block(
        Vec3::new(80.0, 1.0, 80.0),
        Vec3::new(0.0, -0.5, 0.0),
        Material {
            base_color: [0.0; 3],
            roughness: 0.05,
            ..Material::default()
        },
    );
    let roof = block(
        Vec3::new(80.0, 1.0, 80.0),
        Vec3::new(0.0, 8.0, 0.0),
        Material {
            base_color: [0.05; 3],
            ..Material::default()
        },
    );
    let mut list = list_of(vec![floor, roof]);
    list.sky = Sky {
        top_color: [0.9, 0.92, 0.95],
        horizon_color: [1.0; 3],
        ground_color: [0.3; 3],
        environment_intensity: 1.0,
        image: None,
        ..Sky::default()
    };
    list.camera = Camera {
        position: Vec3::new(0.0, 3.0, 6.0),
        look_at: Vec3::new(0.0, 0.0, -6.0),
        fov_y_degrees: 60.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.0;
    let at = (SIZE / 2, SIZE * 3 / 4);
    let brightness = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&camera_probe(false));
    let sky = brightness(pixel(&frames(&mut renderer, &list, 1), at));
    renderer.set_graphics(&camera_probe(true));
    let roofed = brightness(pixel(&frames(&mut renderer, &list, 2), at));
    assert!(
        roofed * 2 < sky,
        "the floor mirrors the dark roof, not the sky: {sky} -> {roofed}"
    );
}

#[test]
fn turning_it_off_frees_it_and_draws_as_before() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = mirror_and_walls();
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&camera_probe(false));
    let before = frames(&mut renderer, &list, 1);
    let bytes = renderer.stats().target_bytes;
    renderer.set_graphics(&camera_probe(true));
    frames(&mut renderer, &list, 2);
    assert!(renderer.scene.camera_probe.is_some());
    assert!(renderer.stats().target_bytes > bytes);
    renderer.set_graphics(&camera_probe(false));
    let after = frames(&mut renderer, &list, 1);
    assert!(renderer.scene.camera_probe.is_none());
    assert_eq!(renderer.stats().target_bytes, bytes);
    assert!(after == before, "drawn as before");
}
