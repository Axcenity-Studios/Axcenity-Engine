//! Items' textures are filtered across several texels where a surface is
//! seen at a glancing angle (RP10, `types::anisotropy`, 4 at Full texture
//! quality), so stripes running away from the camera along a long floor
//! stay stripes toward the horizon instead of blurring to grey.

use super::*;
use crate::Shading;

const SIZE: u32 = 128;
/// The far band's variation (levels) it must keep at 4×: lavapipe gives
/// 2.5 with none, 13.4 at 4× and 25 at 16×.
const FOUR_TIMES: f32 = 8.0;

/// How much the far band of a wide floor striped along its length varies
/// across the picture (the mean absolute difference between neighbouring
/// pixels, in levels), seen level from 4 units up.
fn far_stripes(renderer: &mut TextureRenderer) -> f32 {
    // Stripes four texels wide down the texture's X, which on a block's
    // top runs along the floor's length since its textures stand upright
    // on every face (2026-12-23, 3630d58e7): down its Y, as until then,
    // they lay across the view and the far band was one even grey. In the cloud (lavapipe) the far
    // band varies by about 2.5 levels with no anisotropic filtering and 25
    // with 16.
    let stripes = super::card_set::Made::shared(0x0574_19e6, 256, |x, _| {
        let value = if (x / 4).is_multiple_of(2) { 230 } else { 30 };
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
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let full = far_stripes(&mut renderer);
    let anisotropy = super::super::anisotropy(crate::TextureQuality::Full);
    eprintln!("far stripes: {full:.2} levels between neighbours (anisotropy {anisotropy})");
    // `AXCENITY_ANISOTROPY` may turn it down to compare.
    if anisotropy == 4 {
        assert!(full > FOUR_TIMES, "the far stripes blur to grey: {full:.2}");
    }

    // Half texture quality filters with none; going back to Full makes the
    // sampler again and the materials with it.
    renderer.set_graphics(&GraphicsSettings {
        texture_quality: Some(crate::TextureQuality::Half),
        ..msaa_default()
    });
    let half = far_stripes(&mut renderer);
    renderer.set_graphics(&msaa_default());
    let again = far_stripes(&mut renderer);
    eprintln!("half quality {half:.2}, full again {again:.2}");
    if anisotropy == 4 {
        assert!(
            half < full * 0.5,
            "half quality is as sharp as full: {half:.2} against {full:.2}"
        );
    }
    assert!(
        (again - full).abs() < 0.01,
        "full quality changed: {again:.2} against {full:.2}"
    );
}

#[test]
fn full_texture_quality_filters_across_four_texels_and_lower_ones_none() {
    use crate::TextureQuality;
    assert_eq!(TextureQuality::Full.anisotropy(), 4);
    assert_eq!(TextureQuality::Half.anisotropy(), 1);
    assert_eq!(TextureQuality::Quarter.anisotropy(), 1);
}
