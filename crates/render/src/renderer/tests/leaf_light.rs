//! The sun's light through a leaf (realism pass RP8, `through_thin` in
//! shader.wgsl, `Frame::leaves`): part of it goes on forward, so a leaf
//! lit from behind glows brightest seen against the sun, and the forward
//! lobe passes no more light than an even spread would.

use glam::Vec3;

use super::*;
use crate::GraphicsSettings;
use crate::graphics::{AntiAliasing, Quality};
use crate::renderer::lighting::{LEAF_FORWARD_G, forward_lobe_scale, leaf_light};

/// The frame size, square.
const SIZE: u32 = 64;

/// The linear green of the pixel at `(x, y)`.
fn green(pixels: &[u8], (x, y): (usize, usize)) -> f32 {
    let level = f32::from(pixels[(y * SIZE as usize + x) * 4 + 1]) / 255.0;
    lighting::linear_color([level; 3]).x
}

/// A green leaf, an 8-stud card (a thin block) at the origin facing +Z,
/// the sun low behind it, and no sky: only the sun's light through it.
/// Seen from `eye`, its middle's linear green.
fn through_the_leaf(device: &wgpu::Device, queue: &wgpu::Queue, eye: Vec3) -> f32 {
    let card = DrawItem {
        transform: glam::Mat4::from_scale(Vec3::new(8.0, 8.0, 0.1)),
        material: Material {
            base_color: [0.25, 0.45, 0.15],
            roughness: 0.8,
            double_sided: true,
            translucency: 1.0,
            ..Material::default()
        },
        casts_shadow: false,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![card]);
    list.sky = Sky {
        top_color: [0.0; 3],
        horizon_color: [0.0; 3],
        ground_color: [0.0; 3],
        environment_intensity: 0.0,
        ..Sky::default()
    };
    list.sun.direction = Vec3::new(0.0, 0.25, -1.0).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.0;
    list.shadows.enabled = false;
    list.camera = Camera {
        position: eye,
        look_at: Vec3::ZERO,
        fov_y_degrees: 30.0,
    };
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ..GraphicsSettings::preset(Quality::High)
    });
    renderer.render(&list).unwrap();
    green(
        &renderer.read_pixels(),
        (SIZE as usize / 2, SIZE as usize / 2),
    )
}

#[test]
fn a_leaf_lit_from_behind_glows_brightest_seen_against_the_sun() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // The same leaf, the same sun behind it: straight on, the camera looks
    // through it toward the sun; 60 degrees round, it doesn't. Spread
    // evenly (before RP8) both saw the same.
    let against = through_the_leaf(&device, &queue, Vec3::new(0.0, -2.5, 10.0));
    let aside = through_the_leaf(&device, &queue, Vec3::new(8.66, -2.5, 5.0));
    eprintln!("against the sun {against}, 60 degrees round {aside}");
    assert!(against > 0.01, "light comes through: {against}");
    assert!(
        against > aside * 1.3,
        "{against} seen against the sun, {aside} from aside"
    );
}

#[test]
fn the_forward_lobe_passes_as_much_light_as_an_even_spread() {
    // At g 0 the lobe is the even spread: 4 times 1/4π is 1/π.
    assert!((forward_lobe_scale(0.0) - 4.0).abs() < 1e-3);
    // Light coming straight through, summed over the far side (radiance
    // times the cosine) on a fine grid of directions: 1, as the even
    // spread's 1/π gives.
    for g in [0.2, LEAF_FORWARD_G, 0.8] {
        let scale = forward_lobe_scale(g);
        let (rings, turns) = (400, 64);
        let mut sum = 0.0f64;
        for ring in 0..rings {
            let theta = (ring as f64 + 0.5) / rings as f64 * std::f64::consts::FRAC_PI_2;
            let mu = theta.cos();
            let g = f64::from(g);
            let phase = (1.0 - g * g)
                / (4.0 * std::f64::consts::PI * (1.0 + g * g - 2.0 * g * mu).powf(1.5));
            let ring_area = theta.sin() * (std::f64::consts::FRAC_PI_2 / rings as f64);
            sum += f64::from(scale) * phase * mu * ring_area * turns as f64;
        }
        let passed = sum * (2.0 * std::f64::consts::PI / turns as f64);
        assert!((passed - 1.0).abs() < 0.01, "g {g}: {passed}");
    }
}

#[test]
fn leaves_scatter_forward_by_default() {
    // Without AXCENITY_NO_LEAF_LIGHT or AXCENITY_LEAF_LIGHT set.
    if std::env::var_os("AXCENITY_NO_LEAF_LIGHT").is_some()
        || std::env::var_os("AXCENITY_LEAF_LIGHT").is_some()
    {
        return;
    }
    let [share, g, wrap, scale] = leaf_light();
    assert!(share > 0.0 && g > 0.0 && wrap > 0.0);
    assert_eq!(scale, forward_lobe_scale(g));
}
