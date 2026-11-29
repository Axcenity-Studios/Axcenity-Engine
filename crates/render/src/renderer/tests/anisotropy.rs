//! Items' textures are filtered across many texels where a surface is seen
//! at a glancing angle (RP10, `types::anisotropy`), so stripes running away
//! from the camera along a long floor stay stripes toward the horizon
//! instead of blurring to grey.

use super::*;
use crate::Shading;

const SIZE: u32 = 128;

/// How much the far band of a wide floor striped along its length varies
/// across the picture (the mean absolute difference between neighbouring
/// pixels, in levels), seen level from 4 studs up.
fn far_stripes(device: &wgpu::Device, queue: &wgpu::Queue) -> f32 {
    // Stripes four texels wide down the texture's Y (the floor's length),
    // the same across its X. In the cloud (lavapipe) the far band varies
    // by about 2.5 levels with no anisotropic filtering and 25 with 16.
    let stripes = super::card_set::Made::shared(0x0574_19e5, 256, |_, y| {
        let value = if (y / 4).is_multiple_of(2) { 230 } else { 30 };
        [value, value, value, 255]
    });
    let floor = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(400.0, 0.1, 400.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -200.0),
        ),
        material: Material {
            base_color: [1.0; 3],
            base_color_texture: Some(stripes),
            shading: Shading::Unlit,
            ..Material::default()
        },
        id: 1,
        ..big_block()
    };
    let mut list = list_of(vec![floor]);
    list.camera = Camera {
        position: Vec3::new(0.0, 4.0, 0.0),
        look_at: Vec3::new(0.0, 4.0, -20.0),
        fov_y_degrees: 60.0,
    };
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let luma = |x: u32, y: u32| f32::from(pixels[((y * SIZE + x) * 4) as usize]);
    // The floor's far band: just below the horizon, in the middle third.
    let horizon = (0..SIZE)
        .find(|&y| (0..SIZE).any(|x| luma(x, y) > 5.0))
        .expect("the floor is drawn");
    let rows = horizon + 1..horizon + 7;
    let columns = SIZE / 3..SIZE * 2 / 3;
    let mut sum = 0.0;
    let mut count = 0.0;
    for y in rows {
        for x in columns.clone() {
            sum += (luma(x + 1, y) - luma(x, y)).abs();
            count += 1.0;
        }
    }
    sum / count
}

#[test]
fn stripes_along_a_long_floor_stay_stripes_toward_the_horizon() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let varies = far_stripes(&device, &queue);
    let anisotropy = super::super::anisotropy();
    eprintln!("far stripes: {varies:.2} levels between neighbours (anisotropy {anisotropy})");
    // `AXCENITY_ANISOTROPY` may turn it down to compare.
    if anisotropy >= 16 {
        assert!(varies > 15.0, "the far stripes blur to grey: {varies:.2}");
    }
}
