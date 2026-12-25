//! Depth's precision far off: two surfaces a few millimetres apart a
//! hundred metres and more away don't fight over which is in front
//! (reversed depth, renderer/types.rs `DEPTH_CLEAR`).

use super::*;

/// A unit is 0.35 m.
const METRES_PER_UNIT: f32 = 0.35;
const SIZE: u32 = 256;

/// A green road surface lying `gap_mm` over a red one, seen `metres` away
/// at 10 degrees down through a narrow view that it fills: the share of
/// the picture where the red one shows through.
fn red_showing(device: &wgpu::Device, queue: &wgpu::Queue, metres: f32, gap_mm: f32) -> f32 {
    let away = metres / METRES_PER_UNIT;
    let gap = gap_mm / 1000.0 / METRES_PER_UNIT;
    let slab = |top: f32, color: [f32; 3]| {
        let mut slab = item(Shape::Block, Vec3::ZERO, 1.0);
        slab.transform = Mat4::from_scale_rotation_translation(
            Vec3::new(1000.0, 1.0, 1000.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, top - 0.5, 0.0),
        );
        slab.material.base_color = color;
        slab.material.shading = crate::Shading::Unlit;
        slab.casts_shadow = false;
        slab
    };
    let mut list = list_of(vec![slab(0.0, [1.0, 0.0, 0.0]), slab(gap, [0.0, 1.0, 0.0])]);
    let down = 10f32.to_radians();
    list.camera = Camera {
        position: Vec3::new(0.0, away * down.sin(), away * down.cos()),
        look_at: Vec3::ZERO,
        fov_y_degrees: 4.0,
    };
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Off),
        ..msaa_default()
    });
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let red = pixels
        .chunks_exact(4)
        .filter(|pixel| pixel[0] > pixel[1])
        .count();
    red as f32 / (SIZE * SIZE) as f32
}

/// A road sign's face 4 mm over its backing, or a painted line over the
/// road, 100 and 200 metres away: with the depth the usual way round a
/// step there is 17 and 68 mm and the two flickered through each other
/// (the road assets' signs, 2026-12-25); reversed, about 0.01 mm.
#[test]
fn surfaces_four_millimetres_apart_far_off_dont_fight() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    for metres in [100.0, 200.0] {
        let red = red_showing(&device, &queue, metres, 4.0);
        eprintln!(
            "{metres} m away, 4 mm apart: the one behind shows through {:.2}%",
            red * 100.0
        );
        assert!(red < 0.005, "{metres} m: {:.2}% shows through", red * 100.0);
    }
}
